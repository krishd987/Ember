//! OS-level stats (CPU load, RAM, disk) that don't need vendor drivers.

use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

pub struct SystemStats {
    sys: System,
    disks: Disks,
    ticks: u32,
}

impl Default for SystemStats {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemStats {
    pub fn new() -> Self {
        let sys = System::new_with_specifics(
            RefreshKind::new()
                .with_cpu(CpuRefreshKind::new().with_cpu_usage().with_frequency())
                .with_memory(MemoryRefreshKind::new().with_ram()),
        );
        SystemStats { sys, disks: Disks::new_with_refreshed_list(), ticks: 0 }
    }

    /// (cpu %, cpu MHz, ram used GB, ram total GB, disk used GB, disk total GB)
    pub fn sample(&mut self) -> (f64, Option<u64>, f64, f64, f64, f64) {
        self.sys.refresh_cpu_specifics(CpuRefreshKind::new().with_cpu_usage().with_frequency());
        self.sys.refresh_memory_specifics(MemoryRefreshKind::new().with_ram());
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % 30 == 1 {
            self.disks.refresh_list();
        }
        let cpu = self.sys.global_cpu_usage() as f64;
        let freq = self.sys.cpus().first().map(|c| c.frequency()).filter(|f| *f > 0);
        let gb = 1024.0_f64.powi(3);
        let ram_total = self.sys.total_memory() as f64 / gb;
        let ram_used = self.sys.used_memory() as f64 / gb;
        let (mut dt, mut df) = (0u64, 0u64);
        for d in self.disks.list() {
            dt += d.total_space();
            df += d.available_space();
        }
        (cpu, freq, ram_used, ram_total, (dt - df) as f64 / gb, dt as f64 / gb)
    }
}

pub fn cpu_name() -> String {
    let sys = System::new_with_specifics(RefreshKind::new().with_cpu(CpuRefreshKind::new()));
    sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "CPU".into())
}
