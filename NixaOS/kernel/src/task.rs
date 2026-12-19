extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Running,
    Sleeping,
}

impl TaskState {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskState::Running => "R",
            TaskState::Sleeping => "S",
        }
    }
}

#[derive(Clone)]
pub struct Task {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub user: &'static str,
    pub state: TaskState,
    pub mem_kb: u32,
    pub cpu_pct: u8,
}

static mut TASKS: Option<Vec<Task>> = None;
static mut CURRENT_PID: u32 = 1;

pub fn init() {
    let mut v = Vec::new();
    v.push(Task { pid: 1,   ppid: 0, name: String::from("nixa-init"),       user: "root", state: TaskState::Sleeping, mem_kb: 4096,  cpu_pct: 1 });
    v.push(Task { pid: 12,  ppid: 1, name: String::from("nixa-compositor"), user: "root", state: TaskState::Running,  mem_kb: 18432, cpu_pct: 9 });
    v.push(Task { pid: 18,  ppid: 1, name: String::from("virtio-inputd"),   user: "root", state: TaskState::Running,  mem_kb: 2048,  cpu_pct: 1 });
    v.push(Task { pid: 24,  ppid: 1, name: String::from("nixa-vfsd"),       user: "root", state: TaskState::Sleeping, mem_kb: 3072,  cpu_pct: 0 });
    v.push(Task { pid: 31,  ppid: 1, name: String::from("nixa-blur-fx"),    user: "root", state: TaskState::Running,  mem_kb: 6144,  cpu_pct: 6 });
    v.push(Task { pid: 42,  ppid: 12, name: String::from("nixa-shell"),     user: "nixa", state: TaskState::Sleeping, mem_kb: 2560,  cpu_pct: 0 });
    unsafe {
        TASKS = Some(v);
        CURRENT_PID = 1;
    }
}

pub fn current_pid() -> u32 {
    unsafe { CURRENT_PID }
}

pub fn set_app_metrics(fps: u32, blur_on: bool, open_windows: usize) {
    unsafe {
        if let Some(tasks) = TASKS.as_mut() {
            for t in tasks.iter_mut() {
                match t.name.as_str() {
                    "nixa-compositor" => {
                        t.cpu_pct = (4 + (open_windows as u8) * 2 + (if fps > 45 { 3 } else { 6 })).min(48);
                        t.mem_kb = 14336 + (open_windows as u32) * 2048;
                    }
                    "nixa-blur-fx" => {
                        t.cpu_pct = if blur_on { (5 + open_windows as u8).min(24) } else { 0 };
                        t.state = if blur_on { TaskState::Running } else { TaskState::Sleeping };
                    }
                    "nixa-shell" => {
                        t.state = if open_windows > 0 { TaskState::Running } else { TaskState::Sleeping };
                    }
                    _ => {}
                }
            }
        }
    }
}

pub fn list() -> &'static [Task] {
    unsafe {
        match TASKS.as_ref() {
            Some(v) => v.as_slice(),
            None => &[],
        }
    }
}

pub fn total_cpu_pct() -> u32 {
    let mut sum = 0u32;
    for t in list() {
        sum += t.cpu_pct as u32;
    }
    sum.clamp(1, 98)
}
