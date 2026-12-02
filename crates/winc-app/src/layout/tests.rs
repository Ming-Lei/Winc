//! `layout` 的测试：命中的区域取靠前一条，快速打开面板与查找条的绘制位置点击相容，文件树与侧栏
//! 在动画中的位置，拖动分隔条不回跳，滑块与滚动的换算，设置页的搜索框与整页布局一致。

use super::*;

#[test]
fn hit_takes_the_first_region_under_the_point() {
    let regions = [
        (Rect::new(0.0, 0.0, 10.0, 10.0), 'a'),
        (Rect::new(5.0, 5.0, 10.0, 10.0), 'b'),
    ];
    assert_eq!(hit(&regions, 7.0, 7.0), Some('a'));
    assert_eq!(hit(&regions, 12.0, 12.0), Some('b'));
    assert_eq!(hit(&regions, 30.0, 30.0), None);
}

#[test]
fn connect_dialog_button_widens_to_fit_its_label() {
    let window = Rect::new(0.0, 0.0, 1200.0, 800.0);
    let narrow = DialogLayout::connect_form(window, 0.0);
    assert_eq!(narrow.confirm.w, DIALOG_BUTTON_W);
    // 加宽时右边缘不动，「取消」随之左移，两个按钮之间的间隔不变。
    let wide = DialogLayout::connect_form(window, 130.0);
    assert_eq!(wide.confirm.w, 130.0);
    assert_eq!(wide.confirm.right(), narrow.confirm.right());
    assert_eq!(wide.cancel.w, narrow.cancel.w);
    assert_eq!(
        wide.confirm.x - wide.cancel.right(),
        narrow.confirm.x - narrow.cancel.right()
    );
    assert!(wide.cancel.x > wide.card.x);
}
