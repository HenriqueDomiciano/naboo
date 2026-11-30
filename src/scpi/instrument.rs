use arrayvec::ArrayVec;
use core::result::Result::Ok;
use core::sync::atomic::Ordering;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use heapless::Vec;
use portable_atomic::AtomicU32;
use scpi::{
    error::{Error, ErrorCode},
    parser::parameters::Parameters,
    tree::command::Command,
    Context, Device,
};
pub const CHANNEL_COUNT: usize = 9;
pub type GpioState = Signal<CriticalSectionRawMutex, Vec<Step, 256>>;

pub struct Step {
    pub state: bool,
    pub duration_ms: u32,
}

pub struct Instrument<'a> {
    pub queues: [Vec<Step, 256>; CHANNEL_COUNT],
    pub errors: ArrayVec<Error, 8>,
    pub signals: &'a [GpioState; CHANNEL_COUNT],
    pub gpio_bitmap: &'a AtomicU32,
}

impl Device for Instrument<'_> {
    fn handle_error(&mut self, err: Error) {
        let _ = self.errors.try_push(err);
    }
}

pub struct CmdIdn;
impl Command<Instrument<'_>> for CmdIdn {
    fn query(
        &self,
        _device: &mut Instrument,
        _context: &mut scpi::prelude::Context,
        _params: scpi::tree::prelude::Parameters,
        mut _resp: scpi::tree::prelude::ResponseUnit,
    ) -> scpi::error::Result<()> {
        _resp.data("HenriqueDomiciano,Naboo,0001,1.0.0").finish()
    }
}

pub struct CmdDigState(pub bool);
impl Command<Instrument<'_>> for CmdDigState {
    fn event(
        &self,
        _device: &mut Instrument,
        _context: &mut scpi::prelude::Context,
        mut _params: scpi::tree::prelude::Parameters,
    ) -> scpi::error::Result<()> {
        let channel: usize = _params.next_data().unwrap_or(0);
        if channel == 0 || channel > CHANNEL_COUNT {
            return Err(Error::new(ErrorCode::IllegalParameterValue));
        }
        let duration: u32 = _params.next_data().unwrap_or(0);
        _device.queues[channel - 1]
            .push(Step {
                state: self.0,
                duration_ms: duration,
            })
            .map_err(|_| Error::new(ErrorCode::OutOfMemory))
    }
}

pub struct CmdDigClear;
impl Command<Instrument<'_>> for CmdDigClear {
    fn event(
        &self,
        _device: &mut Instrument,
        _ctx: &mut Context,
        _p: Parameters,
    ) -> scpi::error::Result<()> {
        for queue in &mut _device.queues {
            queue.clear();
        }
        Ok(())
    }
}
pub struct CmdDigExec;
impl Command<Instrument<'_>> for CmdDigExec {
    fn event(
        &self,
        _device: &mut Instrument,
        _ctx: &mut Context,
        _p: Parameters,
    ) -> scpi::error::Result<()> {
        for i in 0..CHANNEL_COUNT {
            if !_device.queues[i].is_empty() {
                let queue = core::mem::take(&mut _device.queues[i]);
                _device.signals[i].signal(queue);
            }
        }
        Ok(())
    }
}

pub struct CmdDigQuery;
impl Command<Instrument<'_>> for CmdDigQuery {
    fn query(
        &self,
        _device: &mut Instrument,
        _context: &mut scpi::prelude::Context,
        mut _params: scpi::tree::prelude::Parameters,
        mut _resp: scpi::tree::prelude::ResponseUnit,
    ) -> scpi::error::Result<()> {
        let channel: usize = _params.next_data().unwrap_or(0);
        if channel == 0 || channel > CHANNEL_COUNT {
            return Err(Error::new(ErrorCode::IllegalParameterValue));
        }
        let high = (_device.gpio_bitmap.load(Ordering::Relaxed) & (1 << (channel - 1))) != 0;
        _resp.data(if high { 1 } else { 0 }).finish()
    }
}
