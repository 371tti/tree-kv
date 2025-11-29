use tree_kv::allocator::{ShardedAlloc, total_used_bytes};

#[global_allocator]
static A: ShardedAlloc = ShardedAlloc;

fn main() {
    let mut v = Vec::new();
    for _ in 0..10000000 {
        let i = [0u8; 1024 * 1024];
        v.push(i);
        println!("Used bytes: {}", total_used_bytes());
    }
    println!("Final Used bytes: {}", total_used_bytes());
}