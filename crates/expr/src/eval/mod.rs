pub(crate) mod astro;
pub(crate) mod condition;
pub(crate) mod exact;
pub(crate) mod number;
pub(crate) mod op;
mod scratch;
mod truth;

use rayon::prelude::*;

use condition::Cond;
use number::Num;
use scratch::Scratch;
use truth::Truth;

const CHUNK: usize = 2048;

pub(crate) fn numbers(root: &Num, rows: usize) -> Vec<f64> {
    let mut values = vec![0.0; rows];

    values.par_chunks_mut(CHUNK).enumerate().for_each_init(
        Scratch::default,
        |scratch, (index, chunk)| {
            root.evaluate(index * CHUNK, chunk, scratch);
        },
    );
    values
}

pub(crate) fn mask(root: &Cond, rows: usize) -> Vec<bool> {
    let mut mask = vec![false; rows];

    mask.par_chunks_mut(CHUNK).enumerate().for_each_init(
        Scratch::default,
        |scratch, (index, chunk)| {
            let mut truths = scratch.truths(chunk.len());
            root.evaluate(index * CHUNK, &mut truths, scratch);

            for (m, &t) in chunk.iter_mut().zip(&truths) {
                *m = t == Truth::TRUE;
            }
            scratch.return_truths(truths);
        },
    );
    mask
}
