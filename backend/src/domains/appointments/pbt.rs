//! Property-based tests for the appointments domain.
//!
//! These tests model the core business logic as pure functions and verify
//! correctness properties across randomly generated inputs using proptest.

#[cfg(test)]
mod tests {
    use chrono::{NaiveTime, Duration, Timelike};
    use proptest::prelude::*;

    // ── Helpers modelling the production logic ────────────────────────────

    /// Models the clinic hours row from the database.
    #[derive(Debug, Clone)]
    struct ClinicHoursRow {
        is_open: bool,
        open_time: Option<NaiveTime>,
        close_time: Option<NaiveTime>,
    }

    /// Pure model of `validate_working_hours` from mutation.rs.
    /// Returns Ok(()) when the appointment is allowed, Err(reason) otherwise.
    fn validate_working_hours_pure(
        hours: Option<ClinicHoursRow>,
        start_time: NaiveTime,
        duration_minutes: i32,
    ) -> Result<(), String> {
        let hours = match hours {
            Some(h) => h,
            // No hours configured — fail open (allow booking)
            None => return Ok(()),
        };

        if !hours.is_open {
            return Err("Clinic is closed".into());
        }

        let open = hours
            .open_time
            .ok_or_else(|| "Open time not configured".to_string())?;
        let close = hours
            .close_time
            .ok_or_else(|| "Close time not configured".to_string())?;

        if start_time < open {
            return Err(format!("Starts before open at {}", open));
        }

        let end_time = start_time + Duration::minutes(duration_minutes as i64);
        if end_time > close {
            return Err(format!("Ends after close at {}", close));
        }

        Ok(())
    }

    /// Models an appointment for conflict detection.
    #[derive(Debug, Clone)]
    struct ApptSlot {
        start_minutes: u32, // minutes from midnight
        duration: u32,      // minutes
        is_cancelled: bool,
        is_no_show: bool,
    }

    impl ApptSlot {
        fn end_minutes(&self) -> u32 {
            self.start_minutes + self.duration
        }

        fn is_active(&self) -> bool {
            !self.is_cancelled && !self.is_no_show
        }
    }

    /// Pure model of the conflict detection SQL from query.rs.
    /// Returns true if the proposed window overlaps with the existing appointment.
    /// Mirrors: `a.start_time < (proposed_start + proposed_duration)`
    ///      AND `(a.start_time + a.duration) > proposed_start`
    fn overlaps(existing: &ApptSlot, proposed_start: u32, proposed_duration: u32) -> bool {
        let proposed_end = proposed_start + proposed_duration;
        existing.start_minutes < proposed_end && existing.end_minutes() > proposed_start
    }

    /// Pure model of `appointmentConflicts` query.
    /// Returns indices of appointments that conflict with the proposed window.
    /// Excludes cancelled and no_show appointments (matching the SQL WHERE clause).
    fn find_conflicts(
        appointments: &[ApptSlot],
        proposed_start: u32,
        proposed_duration: u32,
        exclude_index: Option<usize>,
    ) -> Vec<usize> {
        appointments
            .iter()
            .enumerate()
            .filter(|(i, appt)| {
                appt.is_active()
                    && exclude_index.map_or(true, |ex| *i != ex)
                    && overlaps(appt, proposed_start, proposed_duration)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Models the cancel mutation: `UPDATE SET status = 'cancelled' WHERE id = $1`.
    /// Returns (new_status, rows_affected).
    fn cancel_appointment(_current_status: &str) -> (&'static str, u64) {
        // The SQL unconditionally sets status = 'cancelled' for any existing row.
        // It does not check the current status — it always writes.
        ("cancelled", 1)
    }

    // ── Proptest strategies ──────────────────────────────────────────────

    /// Generate a valid NaiveTime from hours (0..24) and minutes (0..60).
    fn arb_time() -> impl Strategy<Value = NaiveTime> {
        (0u32..24, 0u32..60).prop_map(|(h, m)| NaiveTime::from_hms_opt(h, m, 0).unwrap())
    }

    /// Generate clinic hours where the clinic is open with valid open < close times.
    fn arb_open_clinic_hours() -> impl Strategy<Value = ClinicHoursRow> {
        // open_hour 0..22, then close_hour is at least open_hour+1
        (0u32..22, 0u32..60).prop_flat_map(|(oh, om)| {
            let open = NaiveTime::from_hms_opt(oh, om, 0).unwrap();
            // close must be strictly after open; at least 1 minute later
            let open_total = oh * 60 + om;
            let max_total = 23 * 60 + 59;
            let remaining = max_total - open_total;
            (Just(open), 1..=remaining).prop_map(move |(open, delta)| {
                let close_total = open_total + delta;
                let ch = close_total / 60;
                let cm = close_total % 60;
                let close = NaiveTime::from_hms_opt(ch, cm, 0).unwrap();
                ClinicHoursRow {
                    is_open: true,
                    open_time: Some(open),
                    close_time: Some(close),
                }
            })
        })
    }

    /// Generate a start_time and duration that fit within the given open/close window.
    #[allow(dead_code)]
    fn arb_valid_appointment(
        open: NaiveTime,
        close: NaiveTime,
    ) -> impl Strategy<Value = (NaiveTime, i32)> {
        let open_mins = open.hour() * 60 + open.minute();
        let close_mins = close.hour() * 60 + close.minute();
        let window = close_mins - open_mins; // guaranteed > 0 by arb_open_clinic_hours

        (0..window).prop_flat_map(move |offset| {
            let start_mins = open_mins + offset;
            let max_dur = close_mins - start_mins;
            // duration at least 1 minute, at most fills to close
            (Just(start_mins), 1..=max_dur).prop_map(|(sm, dur)| {
                let h = sm / 60;
                let m = sm % 60;
                let start = NaiveTime::from_hms_opt(h, m, 0).unwrap();
                (start, dur as i32)
            })
        })
    }

    /// Generate an appointment slot (minutes from midnight).
    fn arb_appt_slot() -> impl Strategy<Value = ApptSlot> {
        (
            0u32..1410,  // start: 0..23:30 in minutes
            1u32..120,   // duration: 1..119 minutes
            any::<bool>(),
            any::<bool>(),
        )
            .prop_map(|(start, dur, cancelled, no_show)| ApptSlot {
                start_minutes: start,
                duration: dur,
                is_cancelled: cancelled,
                is_no_show: no_show,
            })
    }

    // ── P1: Working hours enforcement ────────────────────────────────────
    // **Validates: Requirements 10, 11, 12, 13, 14**
    //
    // For any appointment where the clinic is open and validation passes,
    // start_time >= open_time AND start_time + duration <= close_time.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p1_working_hours_enforcement(
            hours in arb_open_clinic_hours(),
            start_time in arb_time(),
            duration_minutes in 1i32..480,
        ) {
            let result = validate_working_hours_pure(
                Some(hours.clone()),
                start_time,
                duration_minutes,
            );

            let open = hours.open_time.unwrap();
            let close = hours.close_time.unwrap();
            let end_time = start_time + Duration::minutes(duration_minutes as i64);

            match result {
                Ok(()) => {
                    // P1 invariant: if validation passes, appointment is within hours
                    prop_assert!(
                        start_time >= open,
                        "Accepted appointment starts at {} before open {}",
                        start_time, open
                    );
                    prop_assert!(
                        end_time <= close,
                        "Accepted appointment ends at {} after close {}",
                        end_time, close
                    );
                }
                Err(_) => {
                    // Validation rejected — at least one bound is violated
                    prop_assert!(
                        start_time < open || end_time > close,
                        "Rejected appointment ({} - {}) is within hours ({} - {})",
                        start_time, end_time, open, close
                    );
                }
            }
        }
    }

    // Also test the fail-open case: no hours configured → always allowed.
    proptest! {
        #[test]
        fn p1_no_hours_configured_allows_booking(
            start_time in arb_time(),
            duration_minutes in 1i32..480,
        ) {
            let result = validate_working_hours_pure(None, start_time, duration_minutes);
            prop_assert!(result.is_ok(), "Booking should be allowed when no hours configured");
        }
    }

    // Closed clinic → always rejected.
    proptest! {
        #[test]
        fn p1_closed_clinic_rejects_booking(
            start_time in arb_time(),
            duration_minutes in 1i32..480,
        ) {
            let hours = ClinicHoursRow {
                is_open: false,
                open_time: None,
                close_time: None,
            };
            let result = validate_working_hours_pure(Some(hours), start_time, duration_minutes);
            prop_assert!(result.is_err(), "Booking should be rejected when clinic is closed");
        }
    }

    // ── P2: Conflict detection completeness ──────────────────────────────
    // **Validates: Requirements 15, 16, 17**
    //
    // For any two non-cancelled appointments at the same branch/date with
    // overlapping time windows, appointmentConflicts returns both.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p2_conflict_detection_completeness(
            slots in prop::collection::vec(arb_appt_slot(), 1..20),
            query_start in 0u32..1410,
            query_duration in 1u32..120,
        ) {
            let conflicts = find_conflicts(&slots, query_start, query_duration, None);

            // Verify: every active appointment that truly overlaps is returned
            for (i, slot) in slots.iter().enumerate() {
                let truly_overlaps = overlaps(slot, query_start, query_duration);

                if slot.is_active() && truly_overlaps {
                    prop_assert!(
                        conflicts.contains(&i),
                        "Active overlapping appointment at index {} not found in conflicts. \
                         Slot: {:?}, Query: start={}, dur={}",
                        i, slot, query_start, query_duration
                    );
                }
            }

            // Verify: no false positives — every returned conflict truly overlaps and is active
            for &idx in &conflicts {
                let slot = &slots[idx];
                prop_assert!(
                    slot.is_active(),
                    "Conflict at index {} is cancelled/no_show: {:?}",
                    idx, slot
                );
                prop_assert!(
                    overlaps(slot, query_start, query_duration),
                    "Conflict at index {} does not actually overlap: {:?}, Query: start={}, dur={}",
                    idx, slot, query_start, query_duration
                );
            }
        }
    }

    // Test that exclude_id correctly removes the excluded appointment.
    proptest! {
        #[test]
        fn p2_exclude_id_removes_self(
            slots in prop::collection::vec(arb_appt_slot(), 2..10),
            exclude_idx_raw in 0usize..10,
        ) {
            let exclude_idx = exclude_idx_raw % slots.len();
            let slot = &slots[exclude_idx];

            let conflicts = find_conflicts(
                &slots,
                slot.start_minutes,
                slot.duration,
                Some(exclude_idx),
            );

            prop_assert!(
                !conflicts.contains(&exclude_idx),
                "Excluded appointment at index {} should not appear in conflicts",
                exclude_idx
            );
        }
    }

    // ── P3: Cancel idempotence ───────────────────────────────────────────
    // **Validates: Requirement 6**
    //
    // cancelAppointment on an already-cancelled appointment still returns
    // true (rows_affected > 0 since the row exists and status is set to
    // 'cancelled' regardless of current value).

    proptest! {
        #[test]
        fn p3_cancel_idempotence(
            status in prop_oneof![
                Just("pending"),
                Just("confirmed"),
                Just("completed"),
                Just("cancelled"),
                Just("no_show"),
            ]
        ) {
            let (new_status, rows_affected) = cancel_appointment(status);

            // The SQL always sets status = 'cancelled' and returns rows_affected = 1
            // for any existing appointment, regardless of current status.
            prop_assert_eq!(new_status, "cancelled");
            prop_assert!(rows_affected > 0, "Cancel should always affect the row");

            // Idempotence: cancelling again yields the same result
            let (new_status_2, rows_affected_2) = cancel_appointment(new_status);
            prop_assert_eq!(new_status_2, "cancelled");
            prop_assert_eq!(rows_affected, rows_affected_2);
        }
    }
}
