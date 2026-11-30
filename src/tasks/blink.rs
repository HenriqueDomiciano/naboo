use embassy_executor::Spawner;
use embassy_rp::gpio::Output;
use embassy_time::{Duration, Timer};

#[embassy_executor::task]
async fn blink_task(mut led: Output<'static>) {
    loop {
        led.toggle();
        Timer::after(Duration::from_millis(500)).await;
    }
}

pub fn spawn(spawner: Spawner, pin: Output<'static>) {
    spawner.spawn(blink_task(pin).expect("Error Spawning Blink"));
}
