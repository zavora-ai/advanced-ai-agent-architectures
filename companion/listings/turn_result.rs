#[derive(Clone, Copy)]
enum Operation {
    Lookup,
    SentReservation,
}

#[derive(Debug, PartialEq)]
enum Next {
    UseAnswer,
    KeepInHistory,
    CheckWarehouseReceipt,
}

fn next_step(op: Operation, turn: u64, active: u64) -> Next {
    match op {
        Operation::SentReservation => Next::CheckWarehouseReceipt,
        Operation::Lookup if turn == active => Next::UseAnswer,
        Operation::Lookup => Next::KeepInHistory,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_current_lookup_answers_the_active_turn() {
        assert_eq!(next_step(Operation::Lookup, 2, 2), Next::UseAnswer);
        assert_eq!(next_step(Operation::Lookup, 1, 2), Next::KeepInHistory);
    }

    #[test]
    fn a_dispatched_reservation_needs_a_receipt_for_either_turn() {
        for originating_turn in [1, 2] {
            assert_eq!(
                next_step(Operation::SentReservation, originating_turn, 2),
                Next::CheckWarehouseReceipt
            );
        }
    }
}
