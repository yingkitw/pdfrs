//! Element rendering: tables, wrapped text, rich paragraphs, and images.

use std::path::{Path, PathBuf};

use crate::elements::TextSegment;
use crate::image;
use crate::table_renderer::{PdfTableHelper, TableStyle};

use super::ContentStreamBuilder;
use crate::pdf_generator::layout::{
    Color, TextAlign, estimated_text_width, line_height, split_long_word_for_wrap,
};
use crate::pdf_generator::text_support::{render_math_text, use_base14_normalization};

impl ContentStreamBuilder {
    /// Render a complete table with borders, text wrapping, and alignment
    pub(super) fn render_table(
        &mut self,
        rows: &[Vec<String>],
        base_font_size: f32,
        alignments: Option<&[crate::elements::TableAlignment]>,
        colspans: &[Vec<u32>],
        rowspans: &[Vec<u32>],
    ) {
        if rows.is_empty() {
            return;
        }

        let table_helper = PdfTableHelper::default();
        let style = TableStyle::default();

        // Convert string rows to TableRow with alignments and spans
        let table_rows = table_helper.convert_rows(rows, alignments, colspans, rowspans);

        // Calculate table dimensions
        let dims = table_helper.renderer().calculate_dimensions(
            &table_rows,
            &style,
            base_font_size,
            self.content_width(),
        );

        if dims.num_cols == 0 || dims.num_rows == 0 {
            return;
        }

        let line_h = line_height(base_font_size);
        let approx_char_width =
            if self.unicode_font_encoder.is_some() && !use_base14_normalization() {
                // Prefer measured average from a typical Latin sample when CID fonts are active.
                self.estimate_text_width("abcdefghijklmnopqrstuvwxyz", base_font_size) / 26.0
            } else {
                base_font_size * 0.5
            };

        // Add margin above table
        self.y -= style.margin_top;

        self.ensure_space(dims.total_height + style.margin_top + style.margin_bottom);
        if self.y < self.layout.content_top() - 1.0 {
            // After column/page advance, re-apply top margin.
            self.y -= style.margin_top;
        }

        let start_x = self.content_left();
        let start_y = self.y;

        // Draw cell background fills (header + zebra striping) before borders
        self.current.extend_from_slice(b"ET\n");
        let mut row_y = start_y;
        for (row_idx, &row_h) in dims.row_heights.iter().enumerate() {
            let bg = if row_idx == 0 {
                style.header_bg_color
            } else if style.zebra_striping && row_idx % 2 == 0 {
                Some(style.alt_row_bg_color)
            } else {
                None
            };
            if let Some((r, g, b)) = bg {
                self.current
                    .extend_from_slice(format!("{} {} {} rg\n", r, g, b).as_bytes());
                self.current.extend_from_slice(
                    format!(
                        "{} {} {} {} re f\n",
                        start_x,
                        row_y - row_h,
                        dims.total_width,
                        row_h
                    )
                    .as_bytes(),
                );
            }
            row_y -= row_h;
        }

        // Draw outer border
        let (br, bg, bb) = style.border_color;
        self.current
            .extend_from_slice(format!("{} {} {} RG\n", br, bg, bb).as_bytes());
        self.current
            .extend_from_slice(format!("{} w\n", style.border_width).as_bytes());
        self.current.extend_from_slice(
            format!(
                "{} {} m {} {} l S\n",
                start_x,
                start_y,
                start_x + dims.total_width,
                start_y
            )
            .as_bytes(),
        );
        self.current.extend_from_slice(
            format!(
                "{} {} m {} {} l S\n",
                start_x,
                start_y - dims.total_height,
                start_x + dims.total_width,
                start_y - dims.total_height
            )
            .as_bytes(),
        );
        self.current.extend_from_slice(
            format!(
                "{} {} m {} {} l S\n",
                start_x,
                start_y,
                start_x,
                start_y - dims.total_height
            )
            .as_bytes(),
        );
        self.current.extend_from_slice(
            format!(
                "{} {} m {} {} l S\n",
                start_x + dims.total_width,
                start_y,
                start_x + dims.total_width,
                start_y - dims.total_height
            )
            .as_bytes(),
        );

        // Draw horizontal grid lines
        let mut current_y = start_y;
        for (i, &row_h) in dims.row_heights.iter().enumerate() {
            if i > 0 {
                let (gr, gg, gb) = style.grid_color;
                self.current
                    .extend_from_slice(format!("{} {} {} RG\n", gr, gg, gb).as_bytes());
                self.current
                    .extend_from_slice(format!("{} w\n", style.grid_line_width).as_bytes());
                self.current.extend_from_slice(
                    format!(
                        "{} {} m {} {} l S\n",
                        start_x,
                        current_y,
                        start_x + dims.total_width,
                        current_y
                    )
                    .as_bytes(),
                );
            }
            current_y -= row_h;
        }

        // Draw vertical grid lines
        let mut current_x = start_x;
        for i in 1..dims.num_cols {
            current_x += dims.column_widths[i - 1];
            let (gr, gg, gb) = style.grid_color;
            self.current
                .extend_from_slice(format!("{} {} {} RG\n", gr, gg, gb).as_bytes());
            self.current
                .extend_from_slice(format!("{} w\n", style.grid_line_width).as_bytes());
            self.current.extend_from_slice(
                format!(
                    "{} {} m {} {} l S\n",
                    current_x,
                    start_y,
                    current_x,
                    start_y - dims.total_height
                )
                .as_bytes(),
            );
        }

        // Resume text block
        self.current.extend_from_slice(b"BT\n");
        self.current.extend_from_slice(b"0 0 0 rg\n");

        // Track cells occupied by rowspan from above so we skip them.
        // occupied[row][col] = true means a rowspan cell from above covers this position.
        let mut occupied: Vec<Vec<bool>> = (0..dims.num_rows)
            .map(|_| vec![false; dims.num_cols])
            .collect();

        // Draw cell contents with wrapping and alignment
        let mut row_y = start_y;
        for (row_idx, row) in table_rows.iter().enumerate() {
            // Use bold font for header row if configured
            if row_idx == 0 && style.header_text_bold {
                self.set_font_with_style(base_font_size, true, false);
            } else {
                self.set_font(base_font_size);
            }
            let mut col_x = start_x;
            let mut col = 0usize;
            for cell in &row.cells {
                if col >= dims.num_cols {
                    break;
                }
                // Skip cells occupied by a rowspan from above
                while col < dims.num_cols && occupied[row_idx][col] {
                    col_x += dims.column_widths[col];
                    col += 1;
                }
                if col >= dims.num_cols {
                    break;
                }

                let cs = cell.colspan.max(1) as usize;
                let rs = cell.rowspan.max(1) as usize;
                let pad_h = cell.padding_h.unwrap_or(style.cell_padding_h);

                // Cell width = sum of spanned column widths
                let cell_width: f32 = (col..col + cs)
                    .take_while(|&i| i < dims.num_cols)
                    .map(|i| dims.column_widths[i])
                    .sum();
                // Cell height = sum of spanned row heights
                let cell_height: f32 = (row_idx..row_idx + rs)
                    .take_while(|&i| i < dims.num_rows)
                    .map(|i| dims.row_heights[i])
                    .sum();

                let max_chars = ((cell_width - pad_h * 2.0) / approx_char_width)
                    .floor()
                    .max(1.0) as usize;

                // Wrap text into lines using the table helper
                let wrapped = table_helper.renderer().wrap_text(&cell.content, max_chars);

                // Calculate vertical centering
                let text_height = wrapped.line_count as f32 * line_h;
                let start_y_pos = row_y - (cell_height - text_height) / 2.0 - line_h / 3.0;

                // Render each line with proper alignment
                let last_line = wrapped.line_count.saturating_sub(1);
                for (line_idx, line) in wrapped.lines.iter().enumerate() {
                    let line_width = self.estimate_text_width(line, base_font_size);

                    // For Justify alignment, word-space all lines except the last
                    if cell.alignment == crate::elements::TableAlignment::Justify
                        && line_idx != last_line
                    {
                        // Render word by word with extra spacing
                        let words: Vec<&str> = line.split_whitespace().collect();
                        if words.len() > 1 {
                            let total_word_width: f32 = words
                                .iter()
                                .map(|w| self.estimate_text_width(w, base_font_size))
                                .sum();
                            let gap = (cell_width - pad_h * 2.0 - total_word_width)
                                / (words.len() - 1) as f32;
                            let mut word_x = col_x + pad_h;
                            let y = start_y_pos - (line_idx as f32 * line_h);
                            for word in &words {
                                self.current.extend_from_slice(
                                    format!("1 0 0 1 {} {} Tm\n", word_x, y).as_bytes(),
                                );
                                self.current.extend_from_slice(
                                    format!("{} Tj\n", self.encode_text_for_current_font(word))
                                        .as_bytes(),
                                );
                                word_x += self.estimate_text_width(word, base_font_size) + gap;
                            }
                            continue;
                        }
                    }

                    // Calculate X position using the table helper
                    let x = table_helper.renderer().calculate_text_x(
                        &cell.alignment,
                        col_x,
                        cell_width,
                        line_width,
                        pad_h,
                    );

                    let y = start_y_pos - (line_idx as f32 * line_h);

                    self.current
                        .extend_from_slice(format!("1 0 0 1 {} {} Tm\n", x, y).as_bytes());
                    self.current.extend_from_slice(
                        format!("{} Tj\n", self.encode_text_for_current_font(line)).as_bytes(),
                    );
                }

                // Mark cells occupied by rowspan
                if rs > 1 {
                    for r in 1..rs {
                        for c in 0..cs {
                            let ri = row_idx + r;
                            let ci = col + c;
                            if ri < dims.num_rows && ci < dims.num_cols {
                                occupied[ri][ci] = true;
                            }
                        }
                    }
                }

                col_x += cell_width;
                col += cs;
            }
            row_y -= dims.row_heights[row_idx];
        }

        self.y -= dims.total_height + style.margin_bottom;
        self.table_counter += 1;
        let caption = format!("Table {}.", self.table_counter);
        let caption_size = base_font_size * 0.85;
        self.set_color(Color::gray());
        self.set_font_with_style(caption_size, false, true);
        self.emit_line_aligned(&caption, caption_size, TextAlign::Center);
        self.set_font_with_style(base_font_size, false, false);
        self.reset_color();
        self.emit_empty_line();
        self.mark_content_placed();
    }

    /// Emit wrapped text that fits within the content width
    pub(super) fn emit_wrapped_text(&mut self, text: &str, font_size: f32) {
        let max_width = self.content_width();

        if self.estimate_text_width(text, font_size) <= max_width {
            self.emit_line(text, font_size);
            return;
        }

        let approx_char_width =
            if self.unicode_font_encoder.is_some() && !use_base14_normalization() {
                // Average Latin advance under Identity-H ≈ 0.5em once real `/W` is used.
                font_size * 0.5
            } else {
                font_size * 0.5
            };
        let max_chars = (max_width / approx_char_width).floor().max(1.0) as usize;

        let words: Vec<String> = text
            .split_whitespace()
            .flat_map(|word| {
                if self.estimate_text_width(word, font_size) > max_width {
                    split_long_word_for_wrap(word, max_chars)
                } else {
                    vec![word.to_string()]
                }
            })
            .collect();

        let mut current_line = String::new();

        for word in words {
            let test_line = if current_line.is_empty() {
                word.clone()
            } else {
                format!("{} {}", current_line, word)
            };

            if self.estimate_text_width(&test_line, font_size) <= max_width {
                current_line = test_line;
            } else {
                if !current_line.is_empty() {
                    self.emit_line(&current_line, font_size);
                }
                current_line = word;
            }
        }

        if !current_line.is_empty() {
            self.emit_line(&current_line, font_size);
        }
    }

    /// Emit a rich paragraph with per-segment bold/italic/code fonts and
    /// total-fit (Knuth–Plass) line breaking. `first_line_indent_em` is the
    /// TeX `\parindent` for this paragraph (0 = flush-left; callers suppress
    /// it for the first paragraph after a heading, as LaTeX does).
    pub(super) fn emit_rich_paragraph(
        &mut self,
        segments: &[TextSegment],
        font_size: f32,
        first_line_indent_em: f32,
    ) {
        #[derive(Clone)]
        struct Run {
            text: String,
            bold: bool,
            italic: bool,
            mono: bool,
            strike: bool,
        }

        let mut runs: Vec<Run> = Vec::new();
        for segment in segments {
            match segment {
                TextSegment::Plain(text) => {
                    if !text.is_empty() {
                        runs.push(Run {
                            text: text.clone(),
                            bold: false,
                            italic: false,
                            mono: false,
                            strike: false,
                        });
                    }
                }
                TextSegment::Strikethrough(text) => {
                    if !text.is_empty() {
                        runs.push(Run {
                            text: text.clone(),
                            bold: false,
                            italic: false,
                            mono: false,
                            strike: true,
                        });
                    }
                }
                TextSegment::Bold(text) => runs.push(Run {
                    text: text.clone(),
                    bold: true,
                    italic: false,
                    mono: false,
                    strike: false,
                }),
                TextSegment::Italic(text) => runs.push(Run {
                    text: text.clone(),
                    bold: false,
                    italic: true,
                    mono: false,
                    strike: false,
                }),
                TextSegment::BoldItalic(text) => runs.push(Run {
                    text: text.clone(),
                    bold: true,
                    italic: true,
                    mono: false,
                    strike: false,
                }),
                TextSegment::Code(code) => runs.push(Run {
                    text: code.clone(),
                    bold: false,
                    italic: false,
                    mono: true,
                    strike: false,
                }),
                TextSegment::MathInline(expr) => runs.push(Run {
                    text: render_math_text(expr),
                    bold: false,
                    italic: true,
                    mono: false,
                    strike: false,
                }),
                TextSegment::Link { text, url } => {
                    runs.push(Run {
                        text: text.clone(),
                        bold: false,
                        italic: false,
                        mono: false,
                        strike: false,
                    });
                    runs.push(Run {
                        text: format!(" ({})", url),
                        bold: false,
                        italic: false,
                        mono: false,
                        strike: false,
                    });
                }
                TextSegment::Citation { key } => {
                    let marker = self.citation_marker(key);
                    runs.push(Run {
                        text: marker,
                        bold: false,
                        italic: false,
                        mono: false,
                        strike: false,
                    });
                }
            }
        }

        if runs.is_empty() {
            return;
        }

        #[derive(Clone)]
        struct Token {
            text: String,
            bold: bool,
            italic: bool,
            mono: bool,
            strike: bool,
            space_before: bool,
        }

        let mut tokens: Vec<Token> = Vec::new();
        let mut prev_ended_with_space = false;
        for run in &runs {
            let starts_with_space = run.text.starts_with(char::is_whitespace);
            let ends_with_space = run.text.ends_with(char::is_whitespace);
            let mut first_in_run = true;
            let mut chars = run.text.chars().peekable();
            while chars.peek().is_some() {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() {
                        break;
                    }
                    word.push(c);
                    chars.next();
                }
                if word.is_empty() {
                    break;
                }
                let space_before = if first_in_run {
                    !tokens.is_empty() && (starts_with_space || prev_ended_with_space)
                } else {
                    true
                };
                first_in_run = false;
                tokens.push(Token {
                    text: word,
                    bold: run.bold,
                    italic: run.italic,
                    mono: run.mono,
                    strike: run.strike,
                    space_before,
                });
            }
            prev_ended_with_space = ends_with_space;
        }

        let max_width = self.content_width();

        let measure = |builder: &Self, text: &str, mono: bool| -> f32 {
            let size = if mono { font_size * 0.9 } else { font_size };
            if mono {
                estimated_text_width(text, size, true)
            } else {
                builder.estimate_text_width(text, size)
            }
        };

        // Box/glue horizontal list: words are boxes, spaces are glue with
        // TeX's default interword flexibility (stretch 1/2, shrink 1/3 of
        // the natural space). Hyphenation-capable words are split into
        // syllable parts separated by `Node::Hyphen` breakpoints (drawn as
        // "-" only when the break is taken).
        let space_w = measure(self, " ", false);
        let hyphen_w = measure(self, "-", false);
        let mut nodes: Vec<crate::typeset::Node> = Vec::with_capacity(tokens.len() * 2);
        let mut pieces: Vec<Token> = Vec::with_capacity(tokens.len() * 2);
        for (i, tok_ref) in tokens.iter().enumerate() {
            let tok: &Token = tok_ref;
            if i > 0 && tok.space_before {
                nodes.push(crate::typeset::Node::Glue {
                    width: space_w,
                    stretch: space_w * 0.5,
                    shrink: space_w / 3.0,
                });
            }
            let points = if tok.mono {
                Vec::new()
            } else {
                self.hyphenation
                    .map(|lang| crate::hyphenate::hyphenation_points(&tok.text, lang))
                    .unwrap_or_default()
            };
            if points.is_empty() {
                nodes.push(crate::typeset::Node::Box {
                    width: measure(self, &tok.text, tok.mono),
                });
                pieces.push(tok.clone());
            } else {
                let chars: Vec<char> = tok.text.chars().collect();
                let mut prev = 0usize;
                for (n, &point) in points.iter().enumerate() {
                    let part: String = chars[prev..point].iter().collect();
                    nodes.push(crate::typeset::Node::Box {
                        width: measure(self, &part, tok.mono),
                    });
                    pieces.push(Token {
                        text: part,
                        space_before: n == 0 && tok.space_before,
                        ..tok_ref.clone()
                    });
                    nodes.push(crate::typeset::Node::Hyphen {
                        cost: crate::hyphenate::HYPHEN_PENALTY,
                        pre_width: hyphen_w,
                    });
                    prev = point;
                }
                let last: String = chars[prev..].iter().collect();
                nodes.push(crate::typeset::Node::Box {
                    width: measure(self, &last, tok.mono),
                });
                pieces.push(Token {
                    text: last,
                    space_before: false,
                    ..tok_ref.clone()
                });
            }
        }

        // Total-fit line breaking (Knuth-Plass with fitness classes);
        // the tolerance is the max glue adjustment ratio
        // (PageLayout::paragraph_tolerance, default 2.0). Falls back
        // to greedy first-fit when the tolerance is unmeetable. The first
        // line is shortened by the paragraph indent (TeX \parindent).
        let indent = first_line_indent_em * font_size;
        let first_width = (max_width - indent).max(1.0);
        let lines = crate::typeset::break_lines_with_first(
            &nodes,
            max_width,
            first_width,
            self.layout.paragraph_tolerance,
        );
        let lh = line_height(font_size);

        // Widow/club control (TeX \widowpenalty / \clubpenalty): never
        // leave a single line at the page bottom (club) or carry a single
        // line to the next page top (widow).
        let capacity = ((self.y - self.layout.margin_bottom) / lh).floor().max(0.0) as usize;
        let chunks = Self::paragraph_line_chunks(lines.len(), capacity);

        // Walk each line: glue advances by its adjusted width, boxes are
        // drawn at the running x position, and a line ending at a hyphen
        // break gets the hyphen glyph appended. Consecutive same-style
        // boxes (the syllable parts of an unbroken word) are merged into
        // one Tj so text extraction stays word-clean.
        let mut piece_idx = 0usize;
        for (chunk_no, &(chunk_start, needs_break)) in chunks.iter().enumerate() {
            if needs_break {
                self.advance_column_or_page();
            }
            let chunk_end = chunks
                .get(chunk_no + 1)
                .map(|&(s, _)| s)
                .unwrap_or(lines.len());
            for line in lines.iter().skip(chunk_start).take(chunk_end - chunk_start) {
                self.ensure_space(lh);
                let mut x = if line.start == 0 {
                    self.content_left() + indent
                } else {
                    self.content_left()
                };
                let mut node_idx = line.start;
                let mut buf = String::new();
                let mut buf_style: Option<(bool, bool, bool, bool)> = None;
                let mut buf_x = x;
                macro_rules! flush_buf {
                    ($at_x:expr) => {
                        if !buf.is_empty() {
                            let (bold, italic, mono, strike) = buf_style.unwrap();
                            if mono {
                                self.set_monospace_font(font_size * 0.9);
                            } else {
                                self.set_font_with_style(font_size, bold, italic);
                            }
                            self.current.extend_from_slice(
                                format!("1 0 0 1 {} {} Tm\n", $at_x, self.y).as_bytes(),
                            );
                            let encoded = self.encode_text_for_current_font(&buf);
                            self.current
                                .extend_from_slice(format!("{} Tj\n", encoded).as_bytes());
                            if strike {
                                let w = measure(self, &buf, mono);
                                let strike_y = self.y + font_size * 0.3;
                                self.draw_line(
                                    $at_x,
                                    strike_y,
                                    $at_x + w,
                                    strike_y,
                                    0.7,
                                    Color::black(),
                                );
                            }
                            buf.clear();
                        }
                    };
                }
                while node_idx < line.end {
                    match nodes[node_idx] {
                        crate::typeset::Node::Glue {
                            width,
                            stretch,
                            shrink,
                        } => {
                            flush_buf!(buf_x);
                            let adjust = if line.ratio > 0.0 {
                                line.ratio * stretch
                            } else {
                                line.ratio * shrink
                            };
                            x += width + adjust;
                            node_idx += 1;
                        }
                        crate::typeset::Node::Penalty { .. }
                        | crate::typeset::Node::Hyphen { .. } => {
                            // Untaken breakpoints draw nothing.
                            node_idx += 1;
                        }
                        crate::typeset::Node::Box { .. } => {
                            let piece = &pieces[piece_idx];
                            piece_idx += 1;
                            let style = (piece.bold, piece.italic, piece.mono, piece.strike);
                            if !buf.is_empty() && buf_style == Some(style) {
                                // Same-style continuation: merge into the buffer.
                                buf.push_str(&piece.text);
                            } else {
                                flush_buf!(buf_x);
                                buf_x = x;
                                buf.push_str(&piece.text);
                                buf_style = Some(style);
                            }
                            x += measure(self, &piece.text, piece.mono);
                            node_idx += 1;
                        }
                    }
                }
                flush_buf!(buf_x);
                // Taken hyphen break: append the glyph in the last piece's style.
                if matches!(
                    nodes.get(line.end),
                    Some(crate::typeset::Node::Hyphen { .. })
                ) && let Some(piece) = pieces.get(piece_idx.saturating_sub(1))
                {
                    if piece.mono {
                        self.set_monospace_font(font_size * 0.9);
                    } else {
                        self.set_font_with_style(font_size, piece.bold, piece.italic);
                    }
                    self.current
                        .extend_from_slice(format!("1 0 0 1 {} {} Tm\n", x, self.y).as_bytes());
                    let encoded = self.encode_text_for_current_font("-");
                    self.current
                        .extend_from_slice(format!("{} Tj\n", encoded).as_bytes());
                }
                self.set_font_with_style(font_size, false, false);
                self.y -= lh;
            }
        }
    }

    /// Widow/club chunking for a paragraph of `lines` lines with room for
    /// `capacity` lines on the current page: fits -> one chunk; capacity <= 1
    /// -> the whole paragraph moves to the next page (club control); a split
    /// otherwise leaves >= 2 lines on each side (widow control).
    fn paragraph_line_chunks(lines: usize, capacity: usize) -> Vec<(usize, bool)> {
        if lines == 0 {
            return Vec::new();
        }
        if lines <= capacity {
            return vec![(0, false)];
        }
        if capacity <= 1 {
            return vec![(0, true)];
        }
        let first_chunk = if lines - capacity == 1 {
            capacity - 1
        } else {
            capacity
        };
        vec![(0, false), (first_chunk, true)]
    }

    fn resolve_image_path(&self, path: &str) -> PathBuf {
        let p = Path::new(path);
        if p.is_absolute() {
            return p.to_path_buf();
        }
        if let Some(base) = &self.image_base_dir {
            let joined = base.join(p);
            return std::fs::canonicalize(&joined).unwrap_or(joined);
        }
        p.to_path_buf()
    }

    /// Embed a raster image (JPEG/PNG/BMP), scaled to the content width.
    pub(super) fn emit_image(&mut self, alt: &str, path: &str) {
        let resolved = self.resolve_image_path(path);
        let loaded = image::load_image_with_alt_text(
            resolved.to_string_lossy().as_ref(),
            if alt.is_empty() {
                None
            } else {
                Some(alt.to_string())
            },
        );

        let Ok(info) = loaded else {
            self.image_errors.push(format!(
                "failed to load image '{}' ({})",
                alt,
                resolved.display()
            ));
            return;
        };

        let max_w = self.content_width();
        let max_h = (self.layout.height * 0.45).min(320.0);
        let (dw, dh) = image::scale_to_fit(info.width, info.height, max_w, max_h);
        let caption_h = line_height(self.base_font_size * 0.85);
        let gap = 6.0;
        self.ensure_space(dh + caption_h + gap * 2.0);
        self.y -= gap;

        let name = format!("Im{}", self.images.len() + 1);
        let x = self.content_left() + (self.content_width() - dw) / 2.0;
        let y_bottom = self.y - dh;

        // Paint outside the text object.
        self.current.extend_from_slice(b"ET\n");
        self.current.extend_from_slice(b"q\n");
        self.current.extend_from_slice(
            format!("{:.2} 0 0 {:.2} {:.2} {:.2} cm\n", dw, dh, x, y_bottom).as_bytes(),
        );
        self.current
            .extend_from_slice(format!("/{} Do\n", name).as_bytes());
        self.current.extend_from_slice(b"Q\n");
        self.current.extend_from_slice(b"BT\n");
        self.set_font_with_style(self.base_font_size, false, false);
        self.reset_color();

        self.images.push((name, info));
        self.y = y_bottom - gap;
        self.mark_content_placed();

        self.figure_counter += 1;
        let caption = if alt.is_empty() {
            format!("Figure {}.", self.figure_counter)
        } else {
            format!("Figure {}. {}", self.figure_counter, alt)
        };
        let caption_size = self.base_font_size * 0.85;
        self.set_color(Color::gray());
        self.set_font_with_style(caption_size, false, true);
        self.emit_line_aligned(&caption, caption_size, TextAlign::Center);
        self.set_font_with_style(self.base_font_size, false, false);
        self.reset_color();
        self.emit_empty_line();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf_generator::PageLayout;

    /// (x, y, text) for each drawn token, in draw order (base14 `(text) Tj`).
    fn drawn_tokens(stream: &str) -> Vec<(f32, f32, String)> {
        let mut out = Vec::new();
        let mut pending: Option<(f32, f32)> = None;
        for line in stream.lines() {
            if let Some(rest) = line.strip_prefix("1 0 0 1 ") {
                let mut parts = rest.split_whitespace();
                if let (Some(x), Some(y)) = (parts.next(), parts.next()) {
                    if let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>()) {
                        pending = Some((x, y));
                        continue;
                    }
                }
            }
            if let Some((x, y)) = pending {
                let trimmed = line.trim();
                if trimmed.starts_with('(') && trimmed.ends_with("Tj") {
                    let text = trimmed
                        .trim_end_matches("Tj")
                        .trim()
                        .trim_start_matches('(')
                        .trim_end_matches(')')
                        .to_string();
                    out.push((x, y, text));
                    pending = None;
                }
            }
        }
        out
    }

    #[test]
    fn paragraph_indent_applies_and_is_suppressed_after_heading() {
        let layout = PageLayout::portrait().with_paragraph_indent_em(1.5);
        let mut b = ContentStreamBuilder::new(12.0, false, layout, None, None);
        let text = "the quick brown fox jumps over the lazy dog";
        // Paragraph right after a heading: no indent (LaTeX semantics).
        b.emit_rich_paragraph(&[TextSegment::Plain(text.to_string())], 12.0, 0.0);
        // Standalone paragraph: indented by 1.5em = 18pt at 12pt type.
        b.emit_rich_paragraph(&[TextSegment::Plain(text.to_string())], 12.0, 1.5);
        let stream = String::from_utf8_lossy(&b.current);
        let tokens = drawn_tokens(&stream);
        assert!(tokens.len() >= 2, "both paragraphs must draw tokens");
        let left = b.content_left();
        let (first_x, _, _) = tokens[0];
        let (second_x, _, _) = tokens[tokens.len() - tokens.len().min(1)..][0];
        let _ = second_x;
        // First paragraph (after heading) starts flush-left.
        assert!(
            (first_x - left).abs() <= 0.5,
            "post-heading paragraph must not indent (x {first_x} vs left {left})"
        );
        // Second paragraph starts at left + 1.5em.
        let indented_x = tokens
            .iter()
            .find(|(_, y, _)| *y < tokens[0].1 - 1.0)
            .map(|(x, _, _)| *x)
            .expect("second paragraph must have tokens on a lower line");
        assert!(
            (indented_x - (left + 18.0)).abs() <= 0.5,
            "standalone paragraph must indent by 1.5em (x {indented_x} vs {})",
            left + 18.0
        );
    }

    #[test]
    fn paragraph_tolerance_changes_line_breaks() {
        let text = TextSegment::Plain(
            "the quick brown fox jumps over the lazy dog near the river bank while children play"
                .to_string(),
        );
        let draw = |tolerance: f32| {
            let layout = PageLayout::portrait().with_paragraph_tolerance(tolerance);
            let mut b = ContentStreamBuilder::new(12.0, false, layout, None, None);
            b.emit_rich_paragraph(std::slice::from_ref(&text), 12.0, 0.0);
            b.current.clone()
        };
        // A near-zero tolerance makes almost every break infeasible (greedy
        // fallback); a huge one lets the DP pick genuinely different breaks.
        assert_ne!(
            draw(0.05),
            draw(8.0),
            "tolerance must reach the line breaker"
        );
    }

    #[test]
    fn rich_paragraph_justifies_non_final_lines() {
        let layout = PageLayout::portrait();
        let mut b = ContentStreamBuilder::new(12.0, false, layout, None, None);
        let text = "the quick brown fox jumps over the lazy dog and then runs far away into the deep dark woods";
        b.emit_rich_paragraph(&[TextSegment::Plain(text.to_string())], 12.0, 0.0);
        let stream = String::from_utf8_lossy(&b.current);
        let tokens = drawn_tokens(&stream);
        assert!(tokens.len() > 4, "paragraph must span several lines");

        // Group tokens by line (y), preserving draw order.
        let mut lines: Vec<(u32, Vec<(f32, String)>)> = Vec::new();
        for (x, y, text) in tokens {
            let key = (y * 10.0).round() as i64 as u32;
            let entry = lines.iter_mut().find(|(k, _)| *k == key).map(|(_, v)| v);
            match entry {
                Some(v) => v.push((x, text)),
                None => lines.push((key, vec![(x, text)])),
            }
        }
        assert!(lines.len() >= 2, "must have multiple lines to justify");

        let left = b.content_left();
        let right = left + b.content_width();
        // Lines are drawn top-down: the last group is the paragraph's final
        // (ragged) line; every earlier line must be justified to the margin.
        for (idx, (_, toks)) in lines.iter().enumerate() {
            let (_, last_x, last_text) = toks.last().map(|(x, t)| ((), *x, t.clone())).unwrap();
            let w = estimated_text_width(&last_text, 12.0, false);
            let right_edge = last_x + w;
            if idx + 1 == lines.len() {
                assert!(
                    right_edge < right - 5.0,
                    "final line must stay ragged (right edge {right_edge} vs margin {right})"
                );
            } else {
                assert!(
                    (right_edge - right).abs() <= 2.0,
                    "justified line {idx} must reach the right margin (edge {right_edge} vs {right})"
                );
            }
        }
    }
}
