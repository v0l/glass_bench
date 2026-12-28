use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use glass_bench_render::{FontSet, Gpu, TextEngine, timed};

struct Kept {
    software: bool,
    gpu: Arc<Gpu>,
    lost: Arc<AtomicBool>,
}

#[derive(Clone, Default)]
pub struct Warm(Arc<Mutex<Option<Kept>>>);

impl Warm {
    pub fn prepare(&self, software: bool, fonts: &FontSet) -> Result<()> {
        if self.gpu(software).is_none() {
            let gpu = if software {
                Gpu::software()?
            } else {
                Gpu::headless()?
            };
            self.keep(software, Arc::new(gpu));
        }
        timed("fonts", || TextEngine::with_fonts(false, fonts));
        Ok(())
    }

    pub(crate) fn gpu(&self, software: bool) -> Option<Arc<Gpu>> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.as_ref().is_some_and(|k| {
            let _ = k.gpu.device.poll(wgpu::PollType::Poll);
            k.lost.load(Ordering::Acquire)
        }) {
            log::warn!("the kept GPU device was lost, opening a new one");
            *kept = None;
        }
        kept.as_ref()
            .filter(|k| k.software == software)
            .map(|k| k.gpu.clone())
    }

    pub(crate) fn keep(&self, software: bool, gpu: Arc<Gpu>) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.as_ref().is_some_and(|k| Arc::ptr_eq(&k.gpu, &gpu)) {
            return;
        }
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        gpu.device.set_device_lost_callback(move |reason, message| {
            log::warn!("GPU device lost ({reason:?}): {message}");
            flag.store(true, Ordering::Release);
        });
        *kept = Some(Kept {
            software,
            gpu,
            lost,
        });
    }
}

#[cfg(all(test, feature = "noop"))]
mod tests {
    use super::*;

    #[test]
    fn a_kept_gpu_is_handed_to_every_clone_that_asks_for_the_same_renderer() {
        let warm = Warm::default();
        assert!(warm.gpu(false).is_none());
        let gpu = Arc::new(Gpu::noop().unwrap());
        warm.clone().keep(false, gpu.clone());
        assert!(Arc::ptr_eq(&warm.gpu(false).unwrap(), &gpu));
        assert!(warm.gpu(true).is_none());
    }

    #[test]
    fn a_lost_device_is_not_handed_out_again() {
        let warm = Warm::default();
        let gpu = Arc::new(Gpu::noop().unwrap());
        warm.keep(false, gpu.clone());
        gpu.device.destroy();
        assert!(warm.gpu(false).is_none());
    }
}
