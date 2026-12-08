/// Largest number of items a list endpoint returns in one page.
pub const MAX_PAGE_SIZE: u64 = 100;

/// Returns the effective `(page, page_size)` for a requested pair: pages start
/// at 1 and the page size is kept within `1..=MAX_PAGE_SIZE`.
pub fn normalize(page: u64, page_size: u64) -> (u64, u64) {
    (page.max(1), page_size.clamp(1, MAX_PAGE_SIZE))
}
