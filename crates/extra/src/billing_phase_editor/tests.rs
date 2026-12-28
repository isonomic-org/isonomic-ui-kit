use super::*;

#[test]
fn money_reads_the_usual_ways() {
    assert_eq!(parse_cents("1250"), Some(125_000));
    assert_eq!(parse_cents("1,250.5"), Some(125_050));
    assert_eq!(parse_cents("$1,250.05"), Some(125_005));
    assert_eq!(parse_cents(".5"), Some(50));
    assert_eq!(parse_cents(""), Some(0));
    assert_eq!(parse_cents("12.345"), None);
    assert_eq!(parse_cents("twelve"), None);
}

#[test]
fn money_writes_with_separators() {
    assert_eq!(money(0), "0.00");
    assert_eq!(money(125_005), "1,250.05");
    assert_eq!(money(123_456_789), "1,234,567.89");
    assert_eq!(money(-500), "-5.00");
}

#[test]
fn dates_read_as_people_write_them() {
    assert_eq!(readable_date("2026-01-01"), "1 Jan 2026");
    assert_eq!(readable_date("2027-11-30"), "30 Nov 2027");
    assert_eq!(readable_date("next week"), "next week");
    assert_eq!(readable_date("2026-13-01"), "2026-13-01");
}

#[test]
fn a_phase_adds_up() {
    let phase = BillingPhase::new("p", "Ramp-up", "2027-01-01", 3)
        .item(LineItem::new("seats", "Seats", 10, 4_000))
        .item(LineItem::new("setup", "Set-up fee", 1, 15_000).repeats(Repeats::Once))
        .discount(10);
    let totals = phase.totals();
    assert_eq!(totals.subtotal, 135_000);
    assert_eq!(totals.discount, 13_500);
    assert_eq!(totals.top_up, 0);
    assert_eq!(totals.monthly, 36_000);
    assert_eq!(totals.first_invoice, 49_500);
    assert_eq!(totals.total, 121_500);
}

#[test]
fn longer_periods_round_up_and_arrears_wait() {
    let phase = BillingPhase::new("p", "Year one", "2027-01-01", 7)
        .item(
            LineItem::new("audit", "Audit", 1, 30_000)
                .repeats(Repeats::Quarterly)
                .in_arrears(),
        )
        .item(LineItem::new("licence", "Licence", 1, 120_000).repeats(Repeats::Yearly));
    assert_eq!(phase.times(&phase.items[0]), 3);
    assert_eq!(phase.times(&phase.items[1]), 1);
    let totals = phase.totals();
    assert_eq!(totals.subtotal, 210_000);
    assert_eq!(totals.first_invoice, 120_000);
}

#[test]
fn a_milestone_bills_each_product_once() {
    let phase = BillingPhase::new("p", "Build-out", "2026-01-01", 6)
        .milestone()
        .item(LineItem::new("care", "Care", 2, 5_000));
    assert_eq!(phase.duration(), "Milestone");
    assert_eq!(phase.totals().total, 10_000);
}

#[test]
fn the_minimum_tops_a_light_phase_up() {
    let phase = BillingPhase::new("p", "Pilot", "2027-01-01", 2)
        .item(LineItem::new("seats", "Seats", 2, 4_000))
        .minimum(20_000);
    let totals = phase.totals();
    assert_eq!(totals.top_up, 4_000);
    assert_eq!(totals.total, 20_000);
}
