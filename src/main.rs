#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use panic_halt as _;

mod tasks;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    tasks::blink::spawn(spawner, p.PIN_25).unwrap();

    loop {
        Timer::after(Duration::from_secs(1)).await;
    }
}
