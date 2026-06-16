/// 解析 #EXTINF 行中的时长（秒）
pub(crate) fn parse_extinf_duration(line: &str) -> Option<f64> {
    if !line.starts_with("#EXTINF:") {
        return None;
    }
    line.trim_start_matches("#EXTINF:")
        .split(',')
        .next()?
        .trim()
        .parse::<f64>()
        .ok()
}

// New concurrent download logic — populated in Tasks 5-8
