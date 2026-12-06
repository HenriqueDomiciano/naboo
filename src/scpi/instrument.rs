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
pub type GpioState = Signal<CriticalSectionRawMutex, Sequence>;
pub type AbortSignal = Signal<CriticalSectionRawMutex, ()>;

#[derive(Clone, Debug)]
pub struct Sequence {
    pub steps: Vec<Step, 256>,
    pub repeat: u32,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub state: bool,
    pub duration_ms: u32,
}

pub struct Instrument<'a> {
    pub queues: [Vec<Step, 256>; CHANNEL_COUNT],
    pub errors: ArrayVec<Error, 8>,
    pub repeats: [u32; CHANNEL_COUNT],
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
        _device.repeats = [1; CHANNEL_COUNT];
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
        device: &mut Instrument,
        _ctx: &mut Context,
        mut params: Parameters,
    ) -> scpi::error::Result<()> {
        let selected: u32 = match params.next_optional_data::<usize>()? {
            None => (1u32 << CHANNEL_COUNT) - 1,
            Some(ch) => {
                if ch == 0 || ch > CHANNEL_COUNT {
                    return Err(Error::new(ErrorCode::IllegalParameterValue));
                }
                1u32 << (ch - 1)
            }
        };

        let mut mask: u32 = 0;
        for (i, queue) in device.queues.iter().enumerate() {
            if !queue.is_empty() && selected & (1 << i) != 0 {
                mask |= 1 << i;
            }
        }
        if mask == 0 {
            return Ok(());
        }

        let running = device.execution_bitmap.fetch_or(mask, Ordering::AcqRel);
        if running & mask != 0 {
            device
                .execution_bitmap
                .fetch_and(!(mask & !running), Ordering::AcqRel);
            return Err(Error::new(ErrorCode::TriggerError));
        }

        for i in 0..CHANNEL_COUNT {
            if mask & (1 << i) != 0 {
                device.signals[i].signal(Sequence {
                    steps: device.queues[i].clone(),
                    repeat: device.repeats[i],
                });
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
        _device.repeats[channel - 1] = 1;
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

pub struct CmdDigRepeat;
impl Command<Instrument<'_>> for CmdDigRepeat {
    fn event(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        mut params: Parameters,
    ) -> scpi::error::Result<()> {
        let channel: usize = params
            .next_data()
            .map_err(|_| Error::new(ErrorCode::MissingParameter))?;
        if channel == 0 || channel > CHANNEL_COUNT {
            return Err(Error::new(ErrorCode::IllegalParameterValue));
        }
        let count: u32 = params
            .next_data()
            .map_err(|_| Error::new(ErrorCode::MissingParameter))?;
        device.repeats[channel - 1] = count;
        Ok(())
    }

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
        resp.data(device.repeats[channel - 1]).finish()
    }
}

pub struct CmdRst;
impl Command<Instrument<'_>> for CmdRst {
    fn event(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        _params: Parameters,
    ) -> scpi::error::Result<()> {
        device.repeats = [1; CHANNEL_COUNT];
        for i in 0..CHANNEL_COUNT {
            device.queues[i].clear();
            if device.execution_bitmap.load(Ordering::Acquire) & (1u32 << i) != 0 {
                device.abort_signal[i].signal(());
            }
        }
        device.gpio_bitmap.store(0, Ordering::Release);
        Ok(())
    }
}

pub struct CmdCls;
impl Command<Instrument<'_>> for CmdCls {
    fn event(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        _params: Parameters,
    ) -> scpi::error::Result<()> {
        device.errors.clear();
        Ok(())
    }
}

pub struct CmdOpcQuery;
impl Command<Instrument<'_>> for CmdOpcQuery {
    fn query(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        _params: Parameters,
        mut resp: ResponseUnit,
    ) -> scpi::error::Result<()> {
        let busy = device.execution_bitmap.load(Ordering::Acquire) != 0;
        resp.data(if busy { 0u8 } else { 1u8 }).finish()
    }
}

pub struct CmdSystErrQuery;
impl Command<Instrument<'_>> for CmdSystErrQuery {
    fn query(
        &self,
        device: &mut Instrument,
        _ctx: &mut Context,
        _params: Parameters,
        mut resp: ResponseUnit,
    ) -> scpi::error::Result<()> {
        if device.errors.is_empty() {
            return resp.data(0i32).data("No error").finish();
        }

        let err = device.errors.remove(0);
        // Adjust if `scpi::error::Error` in your version exposes code/message fields or methods:
        // e.g., `resp.data(err.code as i32).data(err.message).finish()` or `resp.data(defmt::Debug2Format(&err))`
        let _ = err;
        resp.data(-1i32).data("Execution error").finish()
    }
}