use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};

#[embassy_executor::task]
pub async fn blink_task(led: &'static mut (dyn crate::drivers::gpio::DigitalOutput + Send)) {
    loop {
        led.set_state(false);
        Timer::after(Duration::from_millis(500)).await;
        led.set_state(true);
        Timer::after(Duration::from_millis(500)).await;
    }
}

pub fn spawn(spawner: Spawner, pin: &'static mut (dyn crate::drivers::gpio::DigitalOutput + Send)) {
    spawner.spawn(blink_task(pin).expect("Error Spawning Blink"));
}
