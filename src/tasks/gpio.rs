use core::sync::atomic::Ordering;
use embassy_futures::select::{select, Either};
use embassy_rp::gpio::Output;
use portable_atomic::AtomicU32;

use crate::scpi::instrument::{AbortSignal, GpioState};

#[embassy_executor::task(pool_size = 9)]
pub async fn worker_gpio(
    channel: usize,
    mut pin: Output<'static>,
    signal: &'static GpioState,
    abort_signal: &'static AbortSignal,
    gpio_bitmap: &'static AtomicU32,
    execution_bitmap: &'static AtomicU32,
) {
    loop {
        let steps = signal.wait().await;
        let isolated_steps = steps.clone();
        for step in isolated_steps {
            if step.state {
                pin.set_high();
            } else {
                pin.set_low();
            }

            if pin.is_set_high() {
                gpio_bitmap.fetch_or(1 << channel, Ordering::Relaxed);
            } else {
                gpio_bitmap.fetch_and(!(1 << channel), Ordering::Relaxed);
            }
            match select(
                embassy_time::Timer::after_millis(step.duration_ms as u64),
                abort_signal.wait(),
            )
            .await
            {
                Either::First(_) => {}
                Either::Second(_) => {
                    pin.set_low();
                    gpio_bitmap.fetch_and(!(1u32 << channel), Ordering::Relaxed);
                    execution_bitmap.fetch_and(!(1u32 << channel), Ordering::Relaxed);
                    execution_bitmap.fetch_and(!(1 << channel), Ordering::Relaxed);
                    break;
                } // aborted
            }
            abort_signal.reset();
        }
    }
}
