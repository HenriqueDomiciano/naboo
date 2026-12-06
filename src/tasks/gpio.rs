use core::sync::atomic::Ordering;
use embassy_futures::{
    select::{select, Either},
    yield_now,
};
use heapless::Vec;
use portable_atomic::AtomicU32;

use crate::scpi::instrument::{AbortSignal, GpioState, QUEUE_LEN, QueueCell, Step};

#[embassy_executor::task(pool_size = 9)]
pub async fn worker_gpio(
    channel: usize,
    pin: &'static mut (dyn crate::drivers::gpio::DigitalOutput + Send),
    signal: &'static GpioState,
    abort_signal: &'static AbortSignal,
    queue: &'static QueueCell,           
    gpio_bitmap: &'static AtomicU32,
    execution_bitmap: &'static AtomicU32,
) {
    let bit = 1u32 << channel;

    loop {
        let repeat: u32 = signal.wait().await;
        abort_signal.reset();
    
        let seq: Vec<Step, { QUEUE_LEN }> = queue.lock(|q| q.borrow().clone());
    
        let mut done = 0u32;
        let mut aborted = false;
    
        'run: loop {
            if seq.is_empty() {
                break 'run;
            }
            for step in seq.iter() {
                if step.state() {
                    pin.set_state(true);
                    gpio_bitmap.fetch_or(bit, Ordering::AcqRel);
                } else {
                    pin.set_state(false);
                    gpio_bitmap.fetch_and(!bit, Ordering::AcqRel);
                }
    
                match select(
                    embassy_time::Timer::after_millis(step.duration_ms() as u64),
                    abort_signal.wait(),
                )
                .await
                {
                    Either::First(_) => {}
                    Either::Second(_) => {
                        aborted = true;
                        break 'run;
                    }
                }
            }
    
            done = done.saturating_add(1);
            if repeat != 0 && done >= repeat {
                break 'run;
            }
            yield_now().await;
        }

        if aborted {
            pin.set_state(false);
            gpio_bitmap.fetch_and(!bit, Ordering::AcqRel);
        }

        execution_bitmap.fetch_and(!bit, Ordering::AcqRel);
        abort_signal.reset();
    }
}
