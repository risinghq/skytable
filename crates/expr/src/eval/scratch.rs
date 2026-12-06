use super::truth::Truth;

#[derive(Default)]
pub(crate) struct Scratch {
    numbers: Vec<Vec<f64>>,
    truths: Vec<Vec<Truth>>,
}

impl Scratch {
    pub(crate) fn numbers(&mut self, len: usize) -> Vec<f64> {
        let mut buffer = self.numbers.pop().unwrap_or_default();
        buffer.resize(len, 0.0);
        buffer
    }

    pub(crate) fn return_numbers(&mut self, buffer: Vec<f64>) {
        self.numbers.push(buffer);
    }

    pub(crate) fn truths(&mut self, len: usize) -> Vec<Truth> {
        let mut buffer = self.truths.pop().unwrap_or_default();
        buffer.resize(len, Truth::UNKNOWN);
        buffer
    }

    pub(crate) fn return_truths(&mut self, buffer: Vec<Truth>) {
        self.truths.push(buffer);
    }
}
