//! `icons` 模块的测试：缩放下图标的可见性。
//!
//! 图标靠描边绘制，笔画下沿不足一个物理像素的形状（近零半径的圆等）在低缩放下会被光栅化抹掉，
//! 因此按缩放分别统计离屏渲染的亮像素。

use super::*;
use cpui_render::Renderer;

/// 背景下：图标以白色画出，统计亮于 [`INK`] 的像素。
const BACKGROUND: Color = Color::hex(0x000000);
/// 认为是「画上了」的像素：白笔画的边缘经抗锯齿后仍高于该值。
const INK: u32 = 0x40_40_40;
/// 离屏画布的边长（逻辑像素）。
const SIDE: f32 = 40.0;

/// 以缩放 `scale` 在画布中心画出 `icon` 后，亮像素的个数。
///
/// `icon` 是画一个图标的函数，参数为帧、中心点、颜色和剪裁区。
fn ink(scale: f32, icon: impl Fn(&mut Frame<'_>, (f32, f32), Color, Rect)) -> usize {
    let mut renderer =
        Renderer::offscreen(SIDE, SIDE, scale, BACKGROUND).expect("测试机上有系统字体");
    renderer.draw(|frame| {
        let clip = Rect::new(0.0, 0.0, SIDE, SIDE);
        icon(frame, (SIDE / 2.0, SIDE / 2.0), Color::hex(0xffffff), clip);
    });
    renderer.snapshot().map_or(0, |snapshot| {
        snapshot
            .pixels
            .iter()
            .filter(|pixel| (**pixel & 0x00ff_ffff) > INK)
            .count()
    })
}

/// 回归：图标集用半径 0.01 格的圆表示三个点，换算后不足 0.01 逻辑像素；按描边画时
/// 1.0、1.25、1.5 缩放下一笔都画不出来，Git 提交视图的「⋯」按钮只剩底色。
#[test]
fn more_dots_stay_visible_at_every_scale() {
    // 画布上什么都不画时没有亮像素，统计方法本身没有偏差。
    assert_eq!(ink(1.0, |_, _, _, _| {}), 0);
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        // 三个点各约 2 逻辑像素见方；放大 `scale` 倍后有抗锯齿的边缘，保守取一半。
        let least = (3.0 * scale * scale) as usize;
        let drawn = ink(scale, more);
        assert!(drawn >= least, "scale {scale}: {drawn} 个亮像素");
    }
}
