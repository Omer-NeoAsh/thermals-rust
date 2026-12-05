use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::channel::Channel;
use crate::{Backend, Celsius, DeviceId, Kind, Sample, Sensor, SensorId, Value};

pub struct Hwmon {
    root: PathBuf,
    channels: Vec<Channel>,
}

impl Hwmon {
    pub const SYSTEM_ROOT: &str = "/sys/class/hwmon";

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            channels: Vec::new(),
        }
    }
}

impl Backend for Hwmon {
    fn discover(&mut self) -> io::Result<Vec<Sensor>> {
        let chip_directories = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };

        let mut channels = Vec::new();
        for entry in chip_directories {
            channels.extend(discover_chip(&entry?.path()));
        }
        channels.sort_by(|left, right| left.input.cmp(&right.input));

        self.channels = channels;
        Ok(self
            .channels
            .iter()
            .map(|channel| channel.sensor.clone())
            .collect())
    }

    fn sample(&mut self) -> io::Result<Vec<Sample>> {
        Ok(self.channels.iter().filter_map(read_channel).collect())
    }
}

fn discover_chip(chip_directory: &Path) -> Vec<Channel> {
    let Ok(name) = fs::read_to_string(chip_directory.join("name")) else {
        return Vec::new();
    };

    let chip = name.trim();
    let device = match device_name(chip_directory) {
        Some(device) => format!("{chip}@{device}"),
        None => chip.to_string(),
    };
    let Ok(files) = fs::read_dir(chip_directory) else {
        return Vec::new();
    };

    files
        .filter_map(Result::ok)
        .filter_map(|file| {
            let file_name = file.file_name();
            let channel = file_name.to_str()?.strip_suffix("_input")?;
            if !is_temperature_channel(channel) {
                return None;
            }

            Some(Channel {
                sensor: Sensor {
                    id: SensorId::new(format!("{device}/{channel}")),
                    label: channel_label(chip_directory, channel),
                    device: DeviceId::new(device.clone()),
                    kind: Kind::Temperature,
                },
                input: file.path(),
            })
        })
        .collect()
}

fn device_name(chip_directory: &Path) -> Option<String> {
    let target = fs::read_link(chip_directory.join("device")).ok()?;
    Some(target.file_name()?.to_string_lossy().into_owned())
}

fn is_temperature_channel(channel: &str) -> bool {
    channel.strip_prefix("temp").is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn channel_label(chip_directory: &Path, channel: &str) -> String {
    fs::read_to_string(chip_directory.join(format!("{channel}_label")))
        .ok()
        .map(|label| label.trim().to_string())
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| channel.to_string())
}

fn read_channel(channel: &Channel) -> Option<Sample> {
    let millidegrees: i32 = fs::read_to_string(&channel.input)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let celsius = Celsius::new(millidegrees as f32 / 1000.0)?;
    Some(Sample {
        sensor: channel.sensor.id.clone(),
        value: Value::Temperature(celsius),
    })
}
