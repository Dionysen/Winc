//! 各类块的排版：标题、引用、独占一行的公式和可折叠的块。

use super::*;

impl Cx<'_, '_> {
    /// 排一个 `level` 级标题；一、二级标题下方加一道横线，并在 `out` 中记下标题的锚点。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn heading(
        &mut self,
        level: u8,
        inline: &Inline,
        x: f32,
        y: f32,
        width: f32,
        env: Env,
        out: &mut Out,
    ) -> Flow {
        let base = self.base;
        let scale = [2.0, 1.5, 1.25, 1.0, 0.875, 0.85][(level as usize).clamp(1, 6) - 1];
        let size = base * scale;
        let color = if level == 6 {
            self.colors.muted
        } else {
            env.color
        };
        let para = Para {
            size,
            bold: true,
            color,
            line: 1.25,
            align: Align::None,
        };
        let mut flow = match self.heading_number.take() {
            Some(number) => self.numbered_heading(&number, inline, x, y, width, para, out),
            None => self.flow(inline, x, y, width, para, &mut out.items),
        };
        if level <= 2 && self.heading_underline {
            let line_y = y + flow.height + size * 0.3;
            out.items.push(Item::Fill {
                rect: Rect::new(x, line_y, width, 1.0),
                color: self.colors.border,
                radius: 0.0,
            });
            flow.height += size * 0.3 + 1.0;
        }
        out.anchors.push((slug(&inline.text), y, flow.height));
        flow
    }

    /// 排一个带编号 `number` 的标题的文字。
    ///
    /// 靠左的标题编号在左，文字在其右侧折行，各行与第一行对齐。居中、靠右的标题（HTML 写的
    /// `align`）文字照常排，编号放在第一行文字的左侧。编号与文字同字体，基线与第一行对齐，
    /// 不属于块文字，不能选中。
    #[allow(clippy::too_many_arguments)]
    fn numbered_heading(
        &mut self,
        number: &str,
        inline: &Inline,
        x: f32,
        y: f32,
        width: f32,
        para: Para,
        out: &mut Out,
    ) -> Flow {
        let font = Font::new(self.prose, para.size).bold();
        let room = self.frame.measure(font, number) + para.size * 0.5;
        let room = room.min(width * 0.5).round();
        let first = out.items.len();
        let left = inline.align == Align::None || inline.align == Align::Left;
        let flow = match left {
            true => self.flow(inline, x + room, y, width - room, para, &mut out.items),
            false => self.flow(inline, x, y, width, para, &mut out.items),
        };
        let baseline = flow.first_baseline.unwrap_or_else(|| {
            let m = self.frame.metrics(font);
            y + (para.size * para.line - m.ascent - m.descent) / 2.0 + m.ascent
        });
        let at = match left {
            true => x,
            false => {
                let line = out.items[first..].iter().filter_map(|item| match item {
                    Item::Text { x, baseline: b, .. } if (b - baseline).abs() < 0.5 => Some(*x),
                    _ => None,
                });
                (line.fold(x + width, f32::min) - room).max(x)
            }
        };
        out.items.push(Item::Text {
            x: at,
            baseline,
            text: number.into(),
            font,
            color: para.color,
            span: None,
        });
        flow
    }

    /// 排一段引用：左侧一道竖线，内容缩进，上下留出与普通块相同的段间距，整块铺一层同色的淡底。
    ///
    /// `alert` 不为 `None` 时是提示块，按 Inimark 的样式排成一张卡片，见 [`Cx::alert`]。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn quote(
        &mut self,
        alert: Option<Alert>,
        blocks: &[Block],
        x: f32,
        y: f32,
        width: f32,
        env: Env,
        out: &mut Out,
    ) -> Flow {
        if let Some(alert) = alert {
            return self.alert(alert, blocks, x, y, width, env, out);
        }
        let base = self.base;
        let bar = (base * 0.25).round();
        let inner = x + bar + base;
        let room = (width - bar - base).max(1.0);
        let env = Env {
            color: self.colors.muted,
            ..env
        };
        // 上下各留一段与普通块相同的段间距，文字不贴着竖条的两端。
        let pad = base * self.block_spacing;
        let bg_at = out.items.len();
        let flow = self.blocks(blocks, inner, y + pad, room, env, out);
        let height = flow.height + pad * 2.0;
        // 底色是竖条颜色 20% 不透明度的淡色，直角铺满整块，垫在文字下面。
        out.items.insert(
            bg_at,
            Item::Fill {
                rect: Rect::new(x, y, width, height),
                color: self.colors.border.alpha(0.05),
                radius: 0.0,
            },
        );
        out.items.push(Item::Fill {
            rect: Rect::new(x, y, bar, height),
            color: self.colors.border,
            radius: 0.0,
        });
        Flow {
            height,
            first_baseline: flow.first_baseline,
        }
    }

    /// 排一个提示块（`> [!NOTE]` 这类）：与 Inimark 网页版一致的一整块卡片。
    ///
    /// 提示色 14% 的底色、4 逻辑像素圆角，没有边框和竖条；左上角是 1.25 字号大小的图标与同色
    /// 粗体标题，正文在下一行、占满整张卡片，用正文颜色。
    #[allow(clippy::too_many_arguments)]
    fn alert(
        &mut self,
        alert: Alert,
        blocks: &[Block],
        x: f32,
        y: f32,
        width: f32,
        env: Env,
        out: &mut Out,
    ) -> Flow {
        let base = self.base;
        let color = Colors::alert(alert);
        let title = Colors::alert_title(alert);
        // 版式取自 Inimark 的 `.md-alert`：内边距上 0.78em、左右 1em、下 0.82em。
        let pad_x = base;
        let pad_top = (base * 0.78).round();
        let pad_bottom = (base * 0.82).round();
        let icon = (base * 1.25).round();
        let gap = (base * 0.5).round();
        let bg_at = out.items.len();
        // 标题：0.9em、加粗、行高 1.35，在图标那一行里竖直居中。
        let title_size = base * 0.9;
        let inline = Inline {
            text: title.to_owned(),
            runs: vec![winc_preview::markdown::Run {
                end: title.len(),
                style: Style::default(),
            }],
            ..Inline::default()
        };
        let line = 1.35;
        let title_top = y + pad_top + (icon - title_size * line).max(0.0) / 2.0;
        let para = Para {
            size: title_size,
            bold: true,
            color,
            line,
            align: Align::None,
        };
        let text_x = x + pad_x + icon + gap;
        let flow = self.flow(
            &inline,
            text_x,
            title_top,
            (width - pad_x * 2.0 - icon - gap).max(1.0),
            para,
            &mut out.items,
        );
        self.alert_icon(alert, x + pad_x, y + pad_top, icon, color, &mut out.items);
        // 正文占满整张卡片，行距同正文；没有上下边距，卡片的内边距就是它与边缘的距离。
        let top = y + pad_top + icon.max(title_size * line) + gap;
        let env = Env {
            color: self.colors.text,
            ..env
        };
        let body = self.blocks(
            blocks,
            x + pad_x,
            top,
            (width - pad_x * 2.0).max(1.0),
            env,
            out,
        );
        let height = top + body.height + pad_bottom - y;
        out.items.insert(
            bg_at,
            Item::Fill {
                rect: Rect::new(x, y, width, height),
                color: color.alpha(0.14),
                radius: 4.0,
            },
        );
        Flow {
            height,
            first_baseline: flow.first_baseline.or(body.first_baseline),
        }
    }

    /// 在 `(x, y)` 排边长 `size` 的提示块图标。
    ///
    /// 图标是 24×24 坐标里的若干梯形（见 [`alert_icon`]），逐个填成凸多边形；同一颜色不透明，
    /// 相邻梯形共用边也不会露出缝。
    fn alert_icon(
        &mut self,
        alert: Alert,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        out: &mut Vec<Item>,
    ) {
        let scale = size / 24.0;
        for quad in alert_icon::for_alert(alert) {
            let points: Vec<(f32, f32)> = quad
                .iter()
                .map(|&(px, py)| (x + px * scale, y + py * scale))
                .collect();
            let (left, top) = points
                .iter()
                .fold((f32::MAX, f32::MAX), |(l, t), p| (l.min(p.0), t.min(p.1)));
            let (right, bottom) = points
                .iter()
                .fold((f32::MIN, f32::MIN), |(r, b), p| (r.max(p.0), b.max(p.1)));
            out.push(Item::Polygon {
                rect: Rect::new(left, top, right - left, bottom - top),
                points: points.into(),
                color,
            });
        }
    }

    /// 排一个独占一行的公式，水平居中；`source` 是公式在原文中的位置，点击公式时光标移到那里。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn math_block(
        &mut self,
        tex: &str,
        source: usize,
        x: f32,
        y: f32,
        width: f32,
        env: Env,
        out: &mut Out,
    ) -> Flow {
        let base = self.base;
        let mut b = self.math(tex, base, true, env.color);
        // 比一行宽的缩小（最多缩到一半），还宽就让它超出去。
        if b.w > width {
            let size = base * (width / b.w).max(0.5);
            b = self.math(tex, size, true, env.color);
        }
        let pad = base * 0.5;
        let (dx, baseline) = (x + ((width - b.w) / 2.0).max(0.0), y + pad + b.asc);
        out.items
            .extend(b.items.iter().map(|item| item.moved(dx, baseline, 0)));
        // 点击公式时光标移到公式的原文处，进入编辑。
        let height = pad * 2.0 + b.asc + b.desc;
        out.items.push(Item::Spot {
            rect: Rect::new(x, y, width, height),
            at: (self.chars, u32::try_from(source).unwrap_or(0)),
        });
        // 复制、查找时是公式的原文。
        self.text.push_str(tex);
        self.chars += tex.chars().count();
        self.end_paragraph();
        Flow {
            height,
            first_baseline: Some(baseline),
        }
    }

    /// 排一个可折叠的块：标题一行前加展开或收起的箭头，展开时在其下排 `blocks`。
    ///
    /// `id` 标识这个块，`open` 是原文中的初始状态；用户点击标题切换过时取相反的状态。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn details(
        &mut self,
        id: u64,
        open: bool,
        summary: &Inline,
        blocks: &[Block],
        x: f32,
        y: f32,
        width: f32,
        env: Env,
        out: &mut Out,
    ) -> Flow {
        let base = self.base;
        let para = self.body_para(env);
        let open = open != self.toggled.contains(&id);
        let indent = (base * 1.25).round();
        let room = (width - indent).max(1.0);
        let flow = self.flow(summary, x + indent, y, room, para, &mut out.items);
        let arrow = if open { "▾" } else { "▸" };
        self.marker(
            arrow,
            x + indent,
            y,
            flow.first_baseline,
            env.color,
            &mut out.items,
        );
        // 整行都能点；排在标题的链接后面，标题里的链接先认。
        out.items.push(Item::Link {
            occurrence: out.items.len(),
            rect: Rect::new(x, y, width, flow.height),
            url: format!("{DETAILS}{id:x}").into(),
            text: None,
            title: None,
        });
        if !open {
            return flow;
        }
        let top = y + flow.height + base * 0.5;
        let inner = self.blocks(blocks, x, top, width, env, out);
        Flow {
            height: top + inner.height - y,
            first_baseline: flow.first_baseline,
        }
    }

    /// 返回正文段落的样式：正文字号、不加粗、颜色取自 `env`。
    pub(super) fn body_para(&self, env: Env) -> Para {
        Para {
            size: self.base,
            bold: false,
            color: env.color,
            line: self.line_height,
            align: Align::None,
        }
    }
}

/// 返回顶层块 `block` 中包含首个满足 `wanted` 的块的各个收起的折叠块的标识，由外到内。
///
/// `repeat` 和 `toggled` 同 [`Cx::repeat`]、[`Cx::toggled`]。按排版的先后计数，标识与展开这些
/// 折叠块之后排版时的相同。
pub fn closed_around(
    block: &Block,
    repeat: u32,
    toggled: &HashSet<u64>,
    wanted: &dyn Fn(&Block) -> bool,
) -> Vec<u64> {
    let mut search = ClosedAround {
        repeat,
        toggled,
        wanted,
        toggles: HashMap::new(),
        closed: Vec::new(),
    };
    search.find(block);
    search.closed
}

/// [`closed_around`] 的查找状态。
struct ClosedAround<'a> {
    repeat: u32,
    toggled: &'a HashSet<u64>,
    wanted: &'a dyn Fn(&Block) -> bool,
    /// 各开合标识出现的次数，见 [`toggle_key`]。
    toggles: HashMap<u64, u32>,
    /// 包含目标的收起的折叠块。
    closed: Vec<u64>,
}

impl ClosedAround<'_> {
    /// 在 `block` 中查找，返回是否找到。
    fn find(&mut self, block: &Block) -> bool {
        if (self.wanted)(block) {
            return true;
        }
        match block {
            Block::Quote(_, blocks) | Block::Footnote(_, blocks) => self.find_in(blocks),
            Block::List(_, items) => items.iter().any(|item| self.find_in(&item.blocks)),
            Block::Details { open, blocks, .. } => {
                let id = toggle_key(details_id(block), self.repeat, &mut self.toggles);
                if *open == self.toggled.contains(&id) {
                    // 收起的折叠块没有排版，不含目标时其中的折叠块不计数。
                    if !block.any(self.wanted) {
                        return false;
                    }
                    self.closed.push(id);
                }
                self.find_in(blocks)
            }
            _ => false,
        }
    }

    /// 依次在 `blocks` 中查找，返回是否找到。
    fn find_in(&mut self, blocks: &[Block]) -> bool {
        blocks.iter().any(|block| self.find(block))
    }
}
