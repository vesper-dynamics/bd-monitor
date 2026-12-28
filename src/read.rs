//! Fixed, bounded procfs/sysfs reads. No command lines, environments or devices.
use std::{fs::File, io::Read, path::Path};
pub fn text(root: &Path, name: &str, max: usize) -> Option<String> {
    let mut data = Vec::new();
    File::open(root.join(name))
        .ok()?
        .take((max + 1) as u64)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() <= max).then(|| String::from_utf8_lossy(&data).into_owned())
}
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(160)
        .collect()
}
