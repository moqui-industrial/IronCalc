//! Stack for what recurses over a formula. A formula is a tree, and everything
//! that reads, evaluates, writes or changes one calls itself for each level of
//! it. The parser bounds the levels (`MAX_NESTING`, `MAX_HEIGHT` there), and
//! this has the stack for them, however small that of the thread is: past a
//! part of it the work goes on with a stack of its own.

use std::cell::Cell;

/// The stack that formulas may take of the thread that asks. Evaluation keeps
/// the chain of formulas that read one another to less than this, and it is
/// less than is left of the smallest common stacks by what calls the engine.
const SHARED: usize = 384 * 1024;

/// The stack of the work that goes on apart, reserved and not taken until it is
/// used, and what is spared of it. A debug build takes some times as much.
pub(crate) const APART: usize = if cfg!(debug_assertions) { 256 } else { 64 } * 1024 * 1024;
const SPARE: usize = 2 * 1024 * 1024;

/// What may be used where there is no other stack to be had, as in WebAssembly.
const ALONE: usize = 768 * 1024;

/// The levels of a formula that everything which walks it has stack for in the
/// shared part, or where there is no other: the parser takes one with more only
/// when there is a stack of its own to be had (`is_to_be_had`).
pub(crate) const SHARED_LEVELS: usize = if cfg!(debug_assertions) { 48 } else { 512 };

#[cfg(test)]
thread_local! {
    /// A test has no stack to go on with.
    pub(crate) static NONE_TO_BE_HAD: Cell<bool> = const { Cell::new(false) };
}

/// A thread with the stack to go on with.
fn apart() -> std::thread::Builder {
    #[cfg(test)]
    if NONE_TO_BE_HAD.get() {
        // More than there are addresses
        return std::thread::Builder::new().stack_size(isize::MAX as usize);
    }
    std::thread::Builder::new().stack_size(APART)
}

/// Whether there is a stack to go on with, asked before a formula that needs it
/// is taken.
pub(crate) fn is_to_be_had() -> bool {
    let stack = STACK.get();
    stack.limit == APART - SPARE
        || apart()
            .spawn(|| {})
            .is_ok_and(|thread| thread.join().is_ok())
}

#[derive(Clone, Copy)]
struct Stack {
    /// Where it was when the outermost of the work began; 0 when none is.
    base: usize,
    /// What may be used of it, once nothing else is to be had; 0 before.
    limit: usize,
}

const UNUSED: Stack = Stack { base: 0, limit: 0 };

thread_local! {
    static STACK: Cell<Stack> = const { Cell::new(UNUSED) };
}

/// Roughly where the stack is: the address of a local.
#[inline(never)]
pub(crate) fn address() -> usize {
    let marker = 0u8;
    std::hint::black_box(&marker) as *const u8 as usize
}

pub(crate) enum Room {
    Enough,
    /// The work begins here, or has used its part of the stack: go on by way
    /// of `with_room`.
    Low,
    /// There is no more to be had. Only evaluation gets there, with lambdas
    /// that call one another: the levels of one formula fit.
    None,
}

#[inline]
pub(crate) fn room() -> Room {
    let stack = STACK.get();
    if stack.base == 0 {
        return Room::Low;
    }
    let used = stack.base.abs_diff(address());
    match stack.limit {
        0 if used > SHARED => Room::Low,
        limit if limit > 0 && used > limit => Room::None,
        _ => Room::Enough,
    }
}

#[inline]
pub(crate) fn is_low() -> bool {
    matches!(room(), Room::Low)
}

/// What is used of a stack of its own, if the work goes on with one.
pub(crate) fn used_apart() -> Option<usize> {
    let stack = STACK.get();
    (stack.limit > 0).then(|| stack.base.abs_diff(address()))
}

/// Puts back what the stack was, also when the work panics.
struct Restore(Stack);

impl Drop for Restore {
    fn drop(&mut self) {
        STACK.set(self.0);
    }
}

/// Does `work` where there is stack for it: here as a rule, else on a thread of
/// its own, which this one waits for.
///
/// A function that calls itself for the children of a node begins with
/// `if is_low() { return with_room(|| itself(..)); }`.
#[inline(never)]
pub(crate) fn with_room<R: Send>(work: impl FnOnce() -> R + Send) -> R {
    let stack = STACK.get();
    let _restore = Restore(stack);
    if stack.base == 0 {
        STACK.set(Stack {
            base: address(),
            limit: 0,
        });
        return work();
    }
    let mut work = Some(work);
    let done = std::thread::scope(|scope| {
        let left = &mut work;
        let work = move || {
            STACK.set(Stack {
                base: address(),
                limit: APART - SPARE,
            });
            left.take().map(|work| work())
        };
        let thread = apart().spawn_scoped(scope, work);
        thread.ok().and_then(|thread| match thread.join() {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        })
    });
    match (done, work) {
        (Some(result), _) => result,
        (None, Some(work)) => {
            // There is no thread to be had
            STACK.set(Stack {
                limit: ALONE,
                ..stack
            });
            work()
        }
        (None, None) => unreachable!("the work is done once"),
    }
}
