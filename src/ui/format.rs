pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if value == 0 {
        return "0 B".to_string();
    }
    let mut size = value as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", value, UNITS[unit])
    } else if size >= 100.0 {
        format!("{size:.0} {}", UNITS[unit])
    } else if size >= 10.0 {
        format!("{size:.1} {}", UNITS[unit])
    } else {
        format!("{size:.2} {}", UNITS[unit])
    }
}

pub fn speed(value: u64) -> String {
    format!("{}/s", bytes(value))
}

pub fn percent(value: f64) -> String {
    format!("{:.1}%", value * 100.0)
}

pub fn eta(milliseconds: i64) -> String {
    if milliseconds < 0 {
        return "∞".to_string();
    }
    let seconds = milliseconds / 1000;
    if seconds == 0 {
        return "Listo".to_string();
    }
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m {}s", seconds % 60);
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format!("{hours}h {}m", minutes % 60);
    }
    format!("{}d {}h", hours / 24, hours % 24)
}

pub fn mbps(value: f64) -> String {
    format!("{value:.1} Mbps")
}

pub fn duration(ms: u64) -> String {
    if ms < 1000 {
        return "0s".to_string();
    }
    let total_sec = ms / 1000;
    if total_sec < 60 {
        return format!("{total_sec}s");
    }
    let hours = total_sec / 3600;
    let minutes = (total_sec % 3600) / 60;
    let seconds = total_sec % 60;
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m {seconds}s")
    }
}

pub fn speed_mbps_str(bytes_per_sec: u64) -> String {
    let mbps = (bytes_per_sec as f64 * 8.0) / 1_000_000.0;
    format!("{mbps:.1} Mbps")
}

pub fn speed_limit(bps: i64) -> String {
    if bps <= 0 {
        "Sin límite".to_string()
    } else {
        format!("{}/s", bytes(bps as u64))
    }
}
