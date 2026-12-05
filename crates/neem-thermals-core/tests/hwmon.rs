#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use neem_thermals_core::Backend;
use neem_thermals_core::linux::Hwmon;
use tempfile::TempDir;

fn write(root: &Path, relative_path: &str, contents: &str) {
    let path = root.join(relative_path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn link_device(root: &Path, chip_directory: &str, target: &str) {
    symlink(target, root.join(chip_directory).join("device")).unwrap();
}

fn ryzen_with_radeon(root: &Path, cpu_directory: &str, gpu_directory: &str) {
    write(root, &format!("{cpu_directory}/name"), "k10temp\n");
    link_device(root, cpu_directory, "../../../0000:00:18.3");
    write(root, &format!("{cpu_directory}/temp1_input"), "48500\n");
    write(root, &format!("{cpu_directory}/temp1_label"), "Tctl\n");
    write(root, &format!("{cpu_directory}/temp3_input"), "41000\n");
    write(root, &format!("{cpu_directory}/temp3_label"), "Tccd1\n");

    write(root, &format!("{gpu_directory}/name"), "amdgpu\n");
    link_device(root, gpu_directory, "../../../0000:03:00.0");
    write(root, &format!("{gpu_directory}/temp1_input"), "52000\n");
    write(root, &format!("{gpu_directory}/temp1_label"), "edge\n");
    write(root, &format!("{gpu_directory}/fan1_input"), "1200\n");
    write(
        root,
        &format!("{gpu_directory}/power1_average"),
        "45000000\n",
    );
}

fn sensor_ids(hwmon: &mut Hwmon) -> Vec<String> {
    hwmon
        .discover()
        .unwrap()
        .iter()
        .map(|sensor| sensor.id.to_string())
        .collect()
}

fn sample_lines(hwmon: &mut Hwmon) -> Vec<String> {
    hwmon
        .sample()
        .unwrap()
        .iter()
        .map(|sample| sample.to_string())
        .collect()
}

#[test]
fn discovers_temperatures_with_labels() {
    let root = TempDir::new().unwrap();
    ryzen_with_radeon(root.path(), "hwmon0", "hwmon1");
    let mut hwmon = Hwmon::new(root.path());

    let sensors = hwmon.discover().unwrap();
    let described: Vec<String> = sensors
        .iter()
        .map(|sensor| format!("{} = {}", sensor.id, sensor.label))
        .collect();

    assert_eq!(
        described,
        [
            "k10temp@0000:00:18.3/temp1 = Tctl",
            "k10temp@0000:00:18.3/temp3 = Tccd1",
            "amdgpu@0000:03:00.0/temp1 = edge",
        ]
    );
}

#[test]
fn samples_in_degrees_celsius() {
    let root = TempDir::new().unwrap();
    ryzen_with_radeon(root.path(), "hwmon0", "hwmon1");
    let mut hwmon = Hwmon::new(root.path());
    hwmon.discover().unwrap();

    assert_eq!(
        sample_lines(&mut hwmon),
        [
            "k10temp@0000:00:18.3/temp1: 48.5 °C",
            "k10temp@0000:00:18.3/temp3: 41.0 °C",
            "amdgpu@0000:03:00.0/temp1: 52.0 °C",
        ]
    );
}

#[test]
fn ids_survive_hwmon_renumbering() {
    let before_reboot = TempDir::new().unwrap();
    ryzen_with_radeon(before_reboot.path(), "hwmon0", "hwmon1");
    let after_reboot = TempDir::new().unwrap();
    ryzen_with_radeon(after_reboot.path(), "hwmon4", "hwmon2");

    let mut before = sensor_ids(&mut Hwmon::new(before_reboot.path()));
    let mut after = sensor_ids(&mut Hwmon::new(after_reboot.path()));
    before.sort();
    after.sort();

    assert_eq!(before, after);
}

#[test]
fn skips_junk_readings_and_vanished_files() {
    let root = TempDir::new().unwrap();
    write(root.path(), "hwmon0/name", "nvme\n");
    link_device(root.path(), "hwmon0", "../../nvme0");
    write(root.path(), "hwmon0/temp1_input", "");
    write(root.path(), "hwmon0/temp2_input", "garbage\n");
    write(root.path(), "hwmon0/temp3_input", "-5000\n");
    write(root.path(), "hwmon0/temp4_input", "200000\n");
    write(root.path(), "hwmon0/temp5_input", "39900\n");
    write(root.path(), "hwmon0/temp6_input", "40000\n");
    let mut hwmon = Hwmon::new(root.path());
    hwmon.discover().unwrap();

    fs::remove_file(root.path().join("hwmon0/temp6_input")).unwrap();

    assert_eq!(sample_lines(&mut hwmon), ["nvme@nvme0/temp5: 39.9 °C"]);
}

#[test]
fn falls_back_to_chip_name_and_channel_label() {
    let root = TempDir::new().unwrap();
    write(root.path(), "hwmon0/name", "acpitz\n");
    write(root.path(), "hwmon0/temp1_input", "27800\n");
    write(root.path(), "hwmon0/temp1_label", "\n");
    let mut hwmon = Hwmon::new(root.path());

    let sensors = hwmon.discover().unwrap();

    assert_eq!(sensors.len(), 1);
    assert_eq!(sensors[0].id.to_string(), "acpitz/temp1");
    assert_eq!(sensors[0].label, "temp1");
}

#[test]
fn missing_hwmon_directory_means_no_sensors() {
    let root = TempDir::new().unwrap();
    let mut hwmon = Hwmon::new(root.path().join("does-not-exist"));

    assert!(hwmon.discover().unwrap().is_empty());
}
