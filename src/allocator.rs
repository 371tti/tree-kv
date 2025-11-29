use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, Ordering};

pub struct ShardedAlloc;

#[repr(align(64))]
struct Shard(AtomicI64);

const N_SHARDS: usize = 64;

/// 64byte * 64 = 4KB のシャード配列
static SHARDS: [Shard; N_SHARDS] = {
    const ZERO: Shard = Shard(AtomicI64::new(0));
    [ZERO; N_SHARDS]
};

fn shard_index() -> usize {
    #[cfg(target_arch = "x86_64")]
    // CPUのコアIDを利用してシャードを選ぶ
    unsafe {
        let mut aux = 0_u32;
        core::arch::x86_64::__rdtscp(&mut aux);
        let id = (aux as usize) & (N_SHARDS - 1);
        id
    }

    // // 未検証
    // #[cfg(target_arch = "aarch64")]
    // unsafe {
    //     let mut mpidr: u64;
    //     core::arch::asm!("mrs {0}, mpidr_el1", out(reg) mpidr);
    //     // 下位ビットに aff0 = CPU ID が入る
    //     let cpu_id = (mpidr & 0xff) as usize;
    //     cpu_id & (N_SHARDS - 1)
    // }
    
    #[cfg(not(target_arch = "x86_64"))]
    {
        let x = 0u8;
        let addr = &x as *const u8 as usize;
        let id = (addr >> 6) & (N_SHARDS - 1);
        id
    }
}

unsafe impl GlobalAlloc for ShardedAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let size = layout.size();
            let idx = shard_index();
            SHARDS[idx].0.fetch_add(size as i64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn realloc(
        &self,
        ptr: *mut u8,
        layout: Layout,
        new_size: usize,
    ) -> *mut u8 {
        let old_size = layout.size();
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };

        if !new_ptr.is_null() && new_size != old_size {
            let diff = if new_size > old_size {
                new_size as i64 - old_size as i64
            } else {
                old_size as i64 - new_size as i64
            };
            let idx = shard_index();
            if new_size > old_size {
                SHARDS[idx].0.fetch_add(diff, Ordering::Relaxed);
            } else {
                SHARDS[idx].0.fetch_sub(diff, Ordering::Relaxed);
            }
        }

        new_ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let size = layout.size();
        let idx = shard_index();
        SHARDS[idx].0.fetch_sub(size as i64, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

pub fn total_used_bytes() -> usize {
    let mut sum = 0;
    for shard in &SHARDS {
        sum += shard.0.load(Ordering::Relaxed);
    }
    sum as usize
}
