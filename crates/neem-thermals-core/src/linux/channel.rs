use std::path::PathBuf;

use crate::Sensor;

pub struct Channel {
    pub sensor: Sensor,
    pub input: PathBuf,
}
