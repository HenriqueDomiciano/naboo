use embassy_time::{Duration, Timer};

use crate::drivers::gpio::DigitalOutput;

pub async fn blink_task<T: DigitalOutput + Send>(mut led: T) {
    loop {
        led.set_state(false);
        Timer::after(Duration::from_millis(500)).await;
        led.set_state(true);
        Timer::after(Duration::from_millis(500)).await;
    }
}
