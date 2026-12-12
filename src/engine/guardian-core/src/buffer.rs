use std::collections::VecDeque;

/// Fixed-capacity ring buffer that drops oldest items under burst backpressure
/// so memory usage stays strictly bounded.
#[derive(Debug)]
pub struct BoundedRingBuffer<T> {
    capacity: usize,
    items: VecDeque<T>,
    dropped_count: u64,
}

impl<T> BoundedRingBuffer<T> {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            items: VecDeque::with_capacity(cap),
            dropped_count: 0,
        }
    }

    pub fn push(&mut self, item: T) {
        if self.items.len() >= self.capacity {
            self.items.pop_front();
            self.dropped_count = self.dropped_count.saturating_add(1);
        }
        self.items.push_back(item);
    }

    pub fn drain_all(&mut self) -> Vec<T> {
        self.items.drain(..).collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_enforces_capacity_and_tracks_drops() {
        let mut buf = BoundedRingBuffer::new(3);
        buf.push(1);
        buf.push(2);
        buf.push(3);
        assert_eq!(buf.len(), 3);
        assert_eq!(buf.dropped_count(), 0);

        buf.push(4);
        assert_eq!(buf.len(), 3);
        assert_eq!(buf.dropped_count(), 1);
        let drained = buf.drain_all();
        assert_eq!(drained, vec![2, 3, 4]);
    }
}
