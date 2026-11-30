use arrayvec::ArrayVec;
use core::result::Result::Ok;
use core::sync::atomic::Ordering;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use heapless::Vec;
use portable_atomic::AtomicU32;
use scpi::{
    error::{Error, ErrorCode},
    parser::{parameters::Parameters, response::ResponseUnit},
    tree::command::Command,
    Context, Device,
};
pub const CHANNEL_COUNT: usize = 9;
pub type GpioState = Signal<CriticalSectionRawMutex, Vec<Step, 256>>;
pub type AbortSignal = Signal<CriticalSectionRawMutex, ()>;

#[derive(Clone, Debug)]
pub struct Step {
    pub state: bool,
    pub duration_ms: u32,
}

pub struct Instrument<'a> {
    pub queues: [Vec<Step, 256>; CHANNEL_COUNT],
    pub errors: ArrayVec<Error, 8>,
    pub signals: &'a [GpioState; CHANNEL_COUNT],
    pub abort_signal: &'a [AbortSignal; CHANNEL_COUNT],
    pub gpio_bitmap: &'a AtomicU32,
    pub execution_bitmap: &'a AtomicU32,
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
        let mut mask: u32 = 0;
        for (i, queue) in _device.queues.iter().enumerate().take(CHANNEL_COUNT) {
            if !queue.is_empty() {
                mask |= 1 << i;
            }
        }
        if _device.execution_bitmap.load(Ordering::Relaxed) != 0 {
            return Err(Error::new(ErrorCode::TriggerError));
        }
        _device.execution_bitmap.store(mask, Ordering::Relaxed);

        for i in 0..CHANNEL_COUNT {
            if !_device.queues[i].is_empty() {
                let queue = _device.queues[i].clone();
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
pub struct CmdDigQueueQuery;
impl Command<Instrument<'_>> for CmdDigQueueQuery {
    fn query(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        mut params: Parameters,
        mut resp: ResponseUnit,
    ) -> scpi::error::Result<()> {
        let channel: usize = params
            .next_data()
            .map_err(|_| Error::new(ErrorCode::MissingParameter))?;
        if channel == 0 || channel > CHANNEL_COUNT {
            return Err(Error::new(ErrorCode::IllegalParameterValue));
        }

        let queue = &device.queues[channel - 1];
        if queue.is_empty() {
            return resp.data(0u8).finish();
        }

        for step in queue.iter() {
            resp.data(u8::from(step.state)).data(step.duration_ms);
        }
        resp.finish()
    }
}

pub struct CmdDigExecStateQuery;
impl Command<Instrument<'_>> for CmdDigExecStateQuery {
    fn query(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        _params: Parameters,
        mut resp: ResponseUnit,
    ) -> scpi::error::Result<()> {
        let mask = device.execution_bitmap.load(Ordering::Relaxed);
        resp.data(mask).finish()
    }
}

pub struct CmdDigClearQueue;
impl Command<Instrument<'_>> for CmdDigClearQueue {
    fn event(
        &self,
        _device: &mut Instrument,
        _ctx: &mut Context,
        mut _params: Parameters,
    ) -> scpi::error::Result<()> {
        let channel = _params.next_data().unwrap_or(0);
        if channel == 0 || channel > CHANNEL_COUNT {
            return Err(Error::new(ErrorCode::IllegalParameterValue));
        }
        _device.queues[channel - 1].clear();
        Ok(())
    }
}

pub struct CmdDigAbort;
impl Command<Instrument<'_>> for CmdDigAbort {
    fn event(
        &self,
        _device: &mut Instrument,
        _ctx: &mut Context,
        mut _params: Parameters,
    ) -> scpi::error::Result<()> {
        let range = match _params.next_data() {
            Ok(ch) => {
                if ch == 0 || ch > CHANNEL_COUNT {
                    return Err(Error::new(ErrorCode::IllegalParameterValue));
                }
                (ch - 1)..ch
            }
            Err(_) => 0..CHANNEL_COUNT,
        };
        for i in range {
            _device.signals[i].reset();
            if _device.execution_bitmap.load(Ordering::Relaxed) & (1 << i) != 0 {
                _device.abort_signal[i].signal(());
            }
            _device
                .execution_bitmap
                .fetch_and(!(1u32 << i), Ordering::Relaxed);
        }
        Ok(())
    }
}
