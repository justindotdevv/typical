/// Position of a single character on screen.
#[derive(Clone, Copy)]
pub struct GlyphPos {
    pub col: u16,
    pub row: u16,
}

/// Cached layout: maps each character index in the passage to a screen position.
pub struct Layout {
    pub positions: Vec<GlyphPos>,
    pub valid_for_cols: u16,
    pub valid_for_rows: u16,
}

impl Layout {
    /// Compute word-wrapped, centered layout for a passage within the given terminal size.
    /// `max_width` is capped to avoid overly long lines.
    pub fn compute(passage: &str, term_cols: u16, term_rows: u16) -> Self {
        let max_width = term_cols.saturating_sub(4).min(80) as usize; // padding + cap
        let chars: Vec<char> = passage.chars().collect();
        let total = chars.len();

        // Word-wrap into lines (each line is a range of char indices).
        let mut lines: Vec<(usize, usize)> = Vec::new(); // (start, end) exclusive
        let mut line_start = 0;

        while line_start < total {
            if total - line_start <= max_width {
                lines.push((line_start, total));
                break;
            }

            // Find the last space within max_width from line_start.
            let line_end_max = (line_start + max_width).min(total);
            let mut break_at = line_end_max;

            // Search backwards for a space to break on.
            let mut found_space = false;
            for i in (line_start..line_end_max).rev() {
                if chars[i] == ' ' {
                    break_at = i + 1; // include the space on this line
                    found_space = true;
                    break;
                }
            }

            if !found_space {
                // No space found — hard break at max_width.
                break_at = line_end_max;
            }

            lines.push((line_start, break_at));
            line_start = break_at;

            // Skip leading spaces on next line (from word wrap).
            while line_start < total && chars[line_start] == ' ' {
                line_start += 1;
            }
        }

        // Now compute screen positions with centering.
        let num_lines = lines.len();
        let start_row = if (num_lines as u16) < term_rows {
            (term_rows.saturating_sub(num_lines as u16)) / 2
        } else {
            0
        };

        let mut positions = vec![GlyphPos { col: 0, row: 0 }; total];

        for (line_idx, &(start, end)) in lines.iter().enumerate() {
            let line_len = end - start;
            let start_col = if (line_len as u16) < term_cols {
                (term_cols.saturating_sub(line_len as u16)) / 2
            } else {
                0
            };

            for i in start..end {
                positions[i] = GlyphPos {
                    col: start_col + (i - start) as u16,
                    row: start_row + line_idx as u16,
                };
            }
        }

        Self {
            positions,
            valid_for_cols: term_cols,
            valid_for_rows: term_rows,
        }
    }


}
