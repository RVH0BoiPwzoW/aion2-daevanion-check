use crate::{
    model::Database,
    optimizer::{self, CLASS_NAMES, Options, ResultSet},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
#[derive(Clone, Debug)]
pub struct Progress {
    pub percent: u32,
    pub class_id: u32,
    pub points: u32,
    pub text: String,
}
impl Progress {
    pub fn new(board: usize, step: usize, total: usize, options: &Options) -> Self {
        let percent = if total > 0 {
            (((board.saturating_sub(1) * total + step.min(total)) * 100) / (5 * total)).min(99)
                as u32
        } else {
            0
        };
        let class = CLASS_NAMES
            .get(options.class_id.saturating_sub(1) as usize)
            .unwrap_or(&"");
        Self {
            percent,
            class_id: options.class_id,
            points: options.available_points,
            text: format!(
                "계산 중 {percent}% · {class} {}포인트{}",
                options.available_points,
                if board > 0 {
                    format!(" · 보드 {board}/5")
                } else {
                    String::new()
                }
            ),
        }
    }
}
pub struct Outcome {
    pub options: Options,
    pub session: u64,
    pub result: Result<Option<ResultSet>, String>,
}
pub struct Calculation {
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<Progress>>,
    receiver: mpsc::Receiver<Outcome>,
}
impl Calculation {
    pub fn start(db: Arc<Database>, options: Options, session: u64) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(Progress::new(0, 0, 0, &options)));
        let (tx, receiver) = mpsc::channel();
        let c = cancel.clone();
        let p = progress.clone();
        std::thread::spawn(move || {
            let result = optimizer::calculate(&db, &options, &c, |b, s, t| {
                *p.lock().unwrap() = Progress::new(b, s, t, &options)
            });
            if !c.load(Ordering::Acquire) {
                let _ = tx.send(Outcome {
                    options,
                    session,
                    result,
                });
            }
        });
        Self {
            cancel,
            progress,
            receiver,
        }
    }
    pub fn progress(&self) -> Progress {
        self.progress.lock().unwrap().clone()
    }
    pub fn take(&self) -> Option<Outcome> {
        self.receiver.try_recv().ok()
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release)
    }
}
impl Drop for Calculation {
    fn drop(&mut self) {
        self.cancel()
    }
}
