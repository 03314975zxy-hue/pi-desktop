use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

#[cfg(windows)]
mod platform {
    use std::mem::size_of;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::process::Child;

    use anyhow::{bail, Context, Result};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub(super) struct ProcessJob {
        handle: OwnedHandle,
    }

    impl ProcessJob {
        pub(super) fn new() -> Result<Self> {
            // SAFETY: Null security attributes and name request an unnamed job with default security.
            let raw_handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if raw_handle.is_null() {
                return Err(std::io::Error::last_os_error())
                    .context("无法创建用于管理 Pi Web 的 Windows Job Object");
            }

            // SAFETY: CreateJobObjectW returned a unique, non-null owned handle above.
            let handle = unsafe { OwnedHandle::from_raw_handle(raw_handle.cast()) };
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            // SAFETY: `limits` is initialized for the requested information class and remains
            // alive for the duration of the call. The handle belongs to this ProcessJob.
            let configured = unsafe {
                SetInformationJobObject(
                    handle.as_raw_handle().cast(),
                    JobObjectExtendedLimitInformation,
                    std::ptr::addr_of!(limits).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if configured == 0 {
                return Err(std::io::Error::last_os_error())
                    .context("无法配置 Pi Web 进程的自动清理策略");
            }

            Ok(Self { handle })
        }

        pub(super) fn assign(&self, child: &Child) -> Result<()> {
            // SAFETY: Both handles are valid for this call. The child handle is borrowed and
            // remains owned by std::process::Child.
            let assigned = unsafe {
                AssignProcessToJobObject(
                    self.handle.as_raw_handle().cast(),
                    child.as_raw_handle().cast(),
                )
            };
            if assigned == 0 {
                bail!(
                    "无法把 Pi Web 进程加入自动清理组: {}",
                    std::io::Error::last_os_error()
                );
            }
            Ok(())
        }

        pub(super) fn terminate(&self) {
            // SAFETY: The handle remains valid while self is alive. Termination is best-effort
            // during application shutdown, so there is no useful recovery path for failure.
            let _ = unsafe { TerminateJobObject(self.handle.as_raw_handle().cast(), 0) };
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::process::Child;

    use anyhow::Result;

    pub(super) struct ProcessJob;

    impl ProcessJob {
        pub(super) fn new() -> Result<Self> {
            Ok(Self)
        }

        pub(super) fn assign(&self, _child: &Child) -> Result<()> {
            Ok(())
        }

        pub(super) fn terminate(&self) {}
    }
}

use platform::ProcessJob;

pub(crate) fn output_with_timeout(command: &mut Command, timeout: Duration) -> Result<Output> {
    let job = ProcessJob::new()?;
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().context("无法启动子进程")?;

    if let Err(error) = job.assign(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }

    let started = Instant::now();
    loop {
        if child.try_wait().context("无法读取子进程状态")?.is_some() {
            return child.wait_with_output().context("无法读取子进程输出");
        }

        if started.elapsed() >= timeout {
            job.terminate();
            let _ = child.wait();
            bail!("子进程在 {} 秒内没有完成", timeout.as_secs());
        }

        thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(windows)]
pub(crate) fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn hide_console(_command: &mut Command) {}

pub(crate) struct ServerProcess {
    child: Child,
    job: ProcessJob,
}

impl ServerProcess {
    pub(crate) fn spawn(command: &mut Command) -> Result<Self> {
        let job = ProcessJob::new()?;
        let mut child = command.spawn().context("无法启动 Pi Web 进程")?;

        if let Err(error) = job.assign(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }

        Ok(Self { child, job })
    }

    pub(crate) fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        self.child.try_wait().context("无法读取 Pi Web 进程状态")
    }

    fn terminate(&mut self) {
        self.job.terminate();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        self.terminate();
    }
}
