//! 只在显式圈定的一次库测试内记数。无原值、无事件列表，不改变 Budget、规范观察或失败返回。
use std::cell::RefCell;

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Scan {
    pub calls: usize,
    pub rows: usize,
    pub matches: usize,
    pub cells: usize,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Meter {
    // 顺序成功到达各边界时累计的 ValueCells。Evaluation 同时包括转换和目标检查。
    pub input: usize,
    pub pre: usize,
    pub nodes: usize,
    pub target: Option<usize>,
    // 只计已完整返回的聚合。失败的那一次扫描不能当作已完成。
    pub count: Scan,
    pub sum: Scan,
    // 求和扫描因错误中断时，谓词已命中的行数（最后一行未必已完成加法）。
    pub interrupted_sum: Option<usize>,
    // 第一次拒绝时已经扣除的量和本次未获准的申请量。
    pub denied: Option<(usize, usize)>,
    // 任一维度首次拒绝时的已用量和申请量。observe 的申请量为请求的峰值。
    pub refused: Option<(crate::replay::ReplayResource, usize, usize)>,
}

impl Meter {
    pub(in crate::replay) fn aggregate(
        &mut self,
        op: &str,
        rows: usize,
        matches: usize,
        cells: usize,
    ) {
        let scan = match op {
            "count_where" => &mut self.count,
            "sum_where" => &mut self.sum,
            _ => unreachable!(),
        };
        scan.calls += 1;
        scan.rows += rows;
        scan.matches += matches;
        scan.cells += cells;
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Meter>> = const { RefCell::new(None) };
}

pub(in crate::replay) fn record(update: impl FnOnce(&mut Meter)) {
    ACTIVE.with_borrow_mut(|state| {
        if let Some(meter) = state {
            update(meter);
        }
    });
}

pub(crate) fn measure<T>(run: impl FnOnce() -> T) -> (T, Meter) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.take();
        }
    }
    ACTIVE.with_borrow_mut(|slot| {
        assert!(slot.is_none(), "每次只测一次重放");
        *slot = Some(Meter::default());
    });
    let _reset = Reset;
    let result = run();
    (result, ACTIVE.take().unwrap())
}
