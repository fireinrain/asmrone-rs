//! Terminal rendering helpers: aligned tables, work cards and track trees.

use asmrone_sdk::domain::common::Pagination;
use asmrone_sdk::domain::playlist::{PlaylistPage, PlaylistWorks};
use asmrone_sdk::domain::track::TrackFile;
use asmrone_sdk::domain::work::{Circle, Tag, Va, Work};
use asmrone_sdk::{format_bytes, format_duration, format_work_id};

/// Display width, counting East Asian wide characters as two columns.
pub fn width(text: &str) -> usize {
    text.chars().map(|ch| if is_wide(ch) { 2 } else { 1 }).sum()
}

fn is_wide(ch: char) -> bool {
    matches!(ch as u32,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x2FFFD)
}

/// Truncate to `limit` display columns, appending `…` when shortened.
fn truncate(text: &str, limit: usize) -> String {
    if limit == 0 {
        return String::new();
    }
    if width(text) <= limit {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let w = if is_wide(ch) { 2 } else { 1 };
        if used + w > limit.saturating_sub(1) {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// Pad to `width` display columns (left-aligned).
fn pad(text: &str, limit: usize) -> String {
    let visible = width(text);
    let mut out = text.to_owned();
    for _ in visible..limit {
        out.push(' ');
    }
    out
}

/// A simple column-aligned table.
pub struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    widths: Vec<usize>,
    max_widths: Vec<usize>,
}

impl Table {
    pub fn new(headers: &[&str], max_widths: &[usize]) -> Self {
        let widths = headers.iter().map(|h| width(h)).collect();
        Self {
            headers: headers.iter().map(|h| (*h).to_owned()).collect(),
            rows: Vec::new(),
            widths,
            max_widths: max_widths.to_vec(),
        }
    }

    pub fn push(&mut self, row: Vec<String>) {
        for (index, cell) in row.iter().enumerate() {
            if index < self.widths.len() {
                let max = self.max_widths.get(index).copied().unwrap_or(usize::MAX);
                self.widths[index] = self.widths[index].max(width(cell).min(max));
            }
        }
        self.rows.push(row);
    }

    pub fn render(&self, out: &mut String) {
        let header: Vec<String> = self
            .headers
            .iter()
            .enumerate()
            .map(|(index, text)| pad(&truncate(text, self.widths[index]), self.widths[index]))
            .collect();
        out.push_str(&header.join("  "));
        out.push('\n');
        let total: usize =
            self.widths.iter().sum::<usize>() + 2 * self.widths.len().saturating_sub(1);
        out.push_str(&"-".repeat(total));
        out.push('\n');
        for row in &self.rows {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(index, text)| {
                    let limit = self
                        .widths
                        .get(index)
                        .copied()
                        .unwrap_or_else(|| width(text));
                    pad(&truncate(text, limit), limit)
                })
                .collect();
            out.push_str(cells.join("  ").trim_end());
            out.push('\n');
        }
    }
}

/// Format the pagination footer, e.g. `page 1/3 · 41 works`.
pub fn pagination_footer(pagination: &Pagination, unit: &str) -> String {
    if pagination.total_count == 0 {
        return format!("no {unit} found");
    }
    format!(
        "page {}/{} · {} {} total",
        pagination.current_page,
        pagination.total_pages(),
        pagination.total_count,
        unit
    )
}

/// Render a page of works as a table.
pub fn works_table(works: &[Work]) -> String {
    let mut table = Table::new(
        &[
            "#", "ID", "Title", "Circle", "Rating", "DL", "Duration", "Released",
        ],
        &[4, 12, 46, 24, 7, 8, 10, 12],
    );
    for (index, work) in works.iter().enumerate() {
        table.push(vec![
            (index + 1).to_string(),
            format_work_id(work.id),
            work.display_title().to_owned(),
            work.circle
                .as_ref()
                .map(|circle| circle.name.clone())
                .unwrap_or_default(),
            format!("{:.2}", work.rate_average_2dp),
            work.dl_count.to_string(),
            format_duration(u64::from(work.duration)),
            work.release.clone().unwrap_or_default(),
        ]);
    }
    let mut out = String::new();
    table.render(&mut out);
    out
}

/// Render a full work card (multi-line).
pub fn work_card(work: &Work) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{}  {}\n",
        format_work_id(work.id),
        work.display_title()
    ));
    out.push_str(&format!(
        "  rating   {:.2} / 5 ({} votes)   downloads {}\n",
        work.rate_average_2dp, work.rate_count, work.dl_count
    ));
    out.push_str(&format!(
        "  duration {}   price {}   reviews {}\n",
        format_duration(u64::from(work.duration)),
        work.price,
        work.review_count
    ));
    if let Some(release) = &work.release {
        out.push_str(&format!("  released {release}\n"));
    }
    if let Some(circle) = &work.circle {
        out.push_str(&format!("  circle   {}\n", circle.name));
    }
    if !work.vas.is_empty() {
        let names: Vec<&str> = work.vas.iter().map(|va| va.name.as_str()).collect();
        out.push_str(&format!("  vas      {}\n", names.join(", ")));
    }
    if !work.tags.is_empty() {
        let names: Vec<&str> = work.tags.iter().map(|tag| tag.name.as_str()).collect();
        out.push_str(&format!("  tags     {}\n", names.join(", ")));
    }
    let flags = [
        work.has_subtitle.then_some("subtitled"),
        work.is_adult().then_some("adult"),
        work.source_id.as_deref(),
    ];
    let flags: Vec<&str> = flags.into_iter().flatten().collect();
    if !flags.is_empty() {
        out.push_str(&format!("  flags    {}\n", flags.join(", ")));
    }
    if let Some(rating) = work.user_rating {
        out.push_str(&format!("  my rating {rating}\n"));
    }
    if let Some(progress) = work.progress {
        out.push_str(&format!("  my progress {progress}\n"));
    }
    if let Some(url) = &work.source_url {
        out.push_str(&format!("  source   {url}\n"));
    }
    out
}

/// Render the flattened track list as a table.
pub fn tracks_table(files: &[TrackFile]) -> String {
    let mut table = Table::new(
        &["#", "Path", "Duration", "Size", "URL"],
        &[4, 56, 10, 10, 8],
    );
    for (index, file) in files.iter().enumerate() {
        table.push(vec![
            (index + 1).to_string(),
            file.path.clone(),
            file.duration
                .map(|seconds| format_duration(seconds as u64))
                .unwrap_or_default(),
            file.size.map(format_bytes).unwrap_or_default(),
            if file.url.is_some() { "yes" } else { "no" }.to_owned(),
        ]);
    }
    let mut out = String::new();
    table.render(&mut out);
    let total: u64 = files.iter().filter_map(|file| file.size).sum();
    if total > 0 {
        out.push_str(&format!(
            "\n{} files · {} total\n",
            files.len(),
            format_bytes(total)
        ));
    } else {
        out.push_str(&format!("\n{} files\n", files.len()));
    }
    out
}

/// Render a page of playlists.
pub fn playlists_table(page: &PlaylistPage) -> String {
    let mut table = Table::new(
        &["ID", "Name", "Privacy", "Works", "Likes"],
        &[20, 40, 9, 7, 7],
    );
    for playlist in &page.playlists {
        table.push(vec![
            playlist.id.clone(),
            playlist.name.clone(),
            playlist.privacy_level().to_string(),
            playlist.works_count.to_string(),
            playlist.liked_count.to_string(),
        ]);
    }
    let mut out = String::new();
    table.render(&mut out);
    out
}

/// Render the works inside a playlist.
pub fn playlist_works_table(works: &PlaylistWorks) -> String {
    let mut out = works_table(&works.works);
    out.push_str(&pagination_footer(&works.pagination, "works"));
    out.push('\n');
    out
}

/// Render a tag dictionary.
pub fn tags_table(tags: &[Tag], locale: &str) -> String {
    let mut table = Table::new(&["ID", "Name", "Localized", "Works"], &[8, 32, 32, 8]);
    for tag in tags {
        table.push(vec![
            tag.id.to_string(),
            tag.name.clone(),
            tag.localized_name(locale).to_owned(),
            tag.count.to_string(),
        ]);
    }
    let mut out = String::new();
    table.render(&mut out);
    out
}

/// Render a circle dictionary.
pub fn circles_table(circles: &[Circle]) -> String {
    let mut table = Table::new(&["ID", "Name", "Works"], &[16, 48, 8]);
    for circle in circles {
        table.push(vec![
            circle.id.clone().unwrap_or_default(),
            circle.name.clone(),
            circle.count.to_string(),
        ]);
    }
    let mut out = String::new();
    table.render(&mut out);
    out
}

/// Render a voice-actor dictionary.
pub fn vas_table(vas: &[Va]) -> String {
    let mut table = Table::new(&["ID", "Name", "Works"], &[16, 48, 8]);
    for va in vas {
        table.push(vec![
            va.id.clone().unwrap_or_default(),
            va.name.clone(),
            va.count.to_string(),
        ]);
    }
    let mut out = String::new();
    table.render(&mut out);
    out
}

/// Pretty-print any serializable value as indented JSON.
pub fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value)
        .unwrap_or_else(|err| format!("<failed to encode JSON: {err}>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation_respects_wide_chars() {
        assert_eq!(truncate("日本語テキスト", 6), "日本…");
        assert_eq!(truncate("abc", 10), "abc");
    }

    #[test]
    fn padding_aligns_wide_chars() {
        assert_eq!(width(&pad("日本", 6)), 6);
    }

    #[test]
    fn pagination_footer_reports_empty() {
        let page = Pagination::default();
        assert_eq!(pagination_footer(&page, "works"), "no works found");
    }
}
