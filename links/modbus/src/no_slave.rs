//! The slave kinds in a component: there are none. A component listens for nobody (ADR 0086,
//! section 6), so `ip_slave` and `serial_slave` refuse themselves when they are read
//! ([`crate::ProcessOnly`]) and no [`Slave`] is ever made. The driver matches on it as in the native
//! form, where `slave.rs` is this module.

use crate::{Conn, Point, PROCESS_PACKAGE};
use wyrm_core::Value;
use wyrm_driver_api::{Changed, DriverError, Outcome, Remote, Served};
use wyrm_link_io::Instant;

/// A running slave. Nothing is one here.
pub enum Slave {}

pub(crate) async fn open(_conn: &Conn) -> Result<Slave, DriverError> {
    Err(DriverError::Transport(format!(
        "a slave runs in the process package {PROCESS_PACKAGE} of this link only"
    )))
}

impl Slave {
    pub(crate) fn note(&self) -> Option<String> {
        match *self {}
    }

    pub(crate) fn take_changed(&mut self) -> Vec<Changed> {
        match *self {}
    }

    pub(crate) fn take_outcomes(&mut self) -> Vec<Outcome> {
        match *self {}
    }

    pub(crate) fn serve(
        &mut self,
        _devs: &[Served<'_, crate::ModbusDriver>],
    ) -> Vec<(String, String)> {
        match *self {}
    }

    pub(crate) fn set(&mut self, _unit: u8, _p: &Point, _v: &Value) -> Result<(), DriverError> {
        match *self {}
    }

    pub(crate) async fn remote(&mut self) -> Result<(), DriverError> {
        match *self {}
    }

    pub(crate) fn apply_remote(&mut self, _since: Instant) -> Remote {
        match *self {}
    }
}
