pub trait DigitalOutput {
    fn set_state(&mut self, high: bool);
}

#[cfg(feature = "board-rp")]
mod rp_impl {
    use super::DigitalOutput;
    use embassy_rp::gpio::{Level, Output};

    pub struct Rp2040Output(pub Output<'static>);

    impl DigitalOutput for Rp2040Output {
        fn set_state(&mut self, high: bool) {
            self.0.set_level(Level::from(high));
        }
    }
}

#[cfg(feature = "board-rp")]
pub use rp_impl::Rp2040Output;

#[cfg(feature = "board-stm32")]
mod stm32_impl {
    use super::DigitalOutput;
    use embassy_stm32::gpio::{Level, Output};

    pub struct Stm32Output(pub Output<'static>);

    impl DigitalOutput for Stm32Output {
        fn set_state(&mut self, high: bool) {
            self.0.set_level(Level::from(high));
        }
    }
}

#[cfg(feature = "board-stm32")]
pub use stm32_impl::Stm32Output;

#[cfg(test)]
pub mod mock {
    use heapless::Vec;

    use super::DigitalOutput;

    #[derive(Default)]
    pub struct MockOutput {
        pub history: Vec<bool>,
    }

    impl DigitalOutput for MockOutput {
        fn set_state(&mut self, high: bool) {
            self.history.push(high);
        }
    }
}
