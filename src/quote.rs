use serde::Deserialize;

use crate::documents::{DONG_BAO_GIA, SharedInsertFields};

#[derive(Clone, Debug, Deserialize)]
pub struct Quote {
    pub customer: Customer,
    pub lines: Vec<QuoteLine>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Customer {
    pub company_name: String,
    pub address: String,
    pub tax_id: String,
    pub representative: String,
    pub position: String,
    pub delivery_address: Option<String>,
    pub receiver: Option<String>,
    pub receiver_phone: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct QuoteLine {
    pub product_name: String,
    pub product_link: Option<String>,
    pub quantity: u32,
    pub unit_price: u64,
    pub discount_percent: Option<u8>,
    pub warranty: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuoteTotals {
    pub subtotal: u64,
    pub discount: u64,
    pub grand_total: u64,
}

impl QuoteLine {
    pub fn subtotal(&self) -> u64 {
        self.quantity as u64 * self.unit_price
    }

    pub fn discount(&self) -> u64 {
        // Percent discounts round down to whole VND; a value over 100 counts as 100.
        self.subtotal() * self.discount_percent.unwrap_or(0).min(100) as u64 / 100
    }

    pub fn total(&self) -> u64 {
        self.subtotal() - self.discount()
    }
}

impl Quote {
    pub fn validate(&self) -> Result<(), String> {
        for line in &self.lines {
            if let Some(link) = line.product_link.as_deref().map(str::trim)
                && !link.is_empty()
                && !(link.starts_with("http://") || link.starts_with("https://"))
            {
                return Err(format!(
                    "product link must start with http:// or https://: {link}"
                ));
            }
        }
        Ok(())
    }

    pub fn totals(&self) -> QuoteTotals {
        let subtotal = self.lines.iter().map(QuoteLine::subtotal).sum();
        let discount = self.lines.iter().map(QuoteLine::discount).sum();
        QuoteTotals {
            subtotal,
            discount,
            grand_total: subtotal - discount,
        }
    }

    pub fn to_dong_bao_gia(&self) -> Vec<DONG_BAO_GIA> {
        self.lines
            .iter()
            .map(|line| DONG_BAO_GIA {
                THONG_TIN_SP: line.product_name.clone(),
                DON_GIA: format_vnd(line.unit_price),
                SO_LUONG: line.quantity.to_string(),
                THANH_TIEN: format_vnd(line.total()),
                BAO_HANH: line.warranty.clone().unwrap_or_default(),
            })
            .collect()
    }

    pub fn insert_fields(&self) -> SharedInsertFields {
        let customer = &self.customer;
        let mut fields = [
            ("TENDAYDUCONGTY_KHACH", customer.company_name.clone()),
            ("DIACHI_KHACH", customer.address.clone()),
            ("MST_KHACH", customer.tax_id.clone()),
            ("TENDAIDIEN_KHACH", customer.representative.clone()),
            ("CHUCVU_KHACH", customer.position.clone()),
            ("TONGGIA_QUANT", format_vnd(self.totals().grand_total)),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), value))
        .collect::<SharedInsertFields>();
        // shortcut: TONGGIA_TEXT stays caller-supplied, add amount-in-words once the wording is verified.
        for (key, value) in [
            ("DIACHIGIAOHANG_KHACH", &customer.delivery_address),
            ("NGUOINHAN_KHACH", &customer.receiver),
            ("SDTNGUOINHAN_KHACH", &customer.receiver_phone),
        ] {
            if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
                fields.insert(key.to_string(), value.to_string());
            }
        }
        fields
    }
}

pub fn format_vnd(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push('.');
        }
        output.push(digit);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(quantity: u32, unit_price: u64, discount_percent: Option<u8>) -> QuoteLine {
        QuoteLine {
            product_name: "Microsoft 365 Business Basic".into(),
            product_link: None,
            quantity,
            unit_price,
            discount_percent,
            warranty: Some("12 tháng".into()),
        }
    }

    fn quote(lines: Vec<QuoteLine>) -> Quote {
        Quote {
            customer: Customer {
                company_name: "CÔNG TY KIỂM TRA".into(),
                address: "123 Đường Kiểm Tra".into(),
                tax_id: "0123456789".into(),
                representative: "Nguyễn Văn A".into(),
                position: "Giám đốc".into(),
                delivery_address: Some("456 Đường Giao".into()),
                receiver: None,
                receiver_phone: None,
            },
            lines,
        }
    }

    #[test]
    fn line_totals_apply_discount_and_round_down() {
        let discounted = line(2, 1_000_000, Some(10));
        assert_eq!(discounted.subtotal(), 2_000_000);
        assert_eq!(discounted.discount(), 200_000);
        assert_eq!(discounted.total(), 1_800_000);

        let rounded = line(1, 999, Some(10));
        assert_eq!(rounded.discount(), 99);
        assert_eq!(rounded.total(), 900);

        let clamped = line(1, 1_000, Some(150));
        assert_eq!(clamped.discount(), 1_000);
        assert_eq!(clamped.total(), 0);
    }

    #[test]
    fn totals_sum_lines_deterministically() {
        let sample = quote(vec![line(2, 1_000_000, Some(10)), line(1, 500_000, None)]);
        let first = sample.totals();
        assert_eq!(first.subtotal, 2_500_000);
        assert_eq!(first.discount, 200_000);
        assert_eq!(first.grand_total, 2_300_000);
        assert_eq!(sample.totals(), first);

        let empty = quote(vec![]);
        assert_eq!(
            empty.totals(),
            QuoteTotals {
                subtotal: 0,
                discount: 0,
                grand_total: 0
            }
        );
    }

    #[test]
    fn maps_lines_to_dong_bao_gia_with_vn_formatting() {
        let quote = quote(vec![line(2, 1_000_000, Some(10))]);
        let lines = quote.to_dong_bao_gia();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].THONG_TIN_SP, "Microsoft 365 Business Basic");
        assert_eq!(lines[0].DON_GIA, "1.000.000");
        assert_eq!(lines[0].SO_LUONG, "2");
        assert_eq!(lines[0].THANH_TIEN, "1.800.000");
        assert_eq!(lines[0].BAO_HANH, "12 tháng");
    }

    #[test]
    fn insert_fields_carry_customer_and_grand_total() {
        let quote = quote(vec![line(2, 1_000_000, Some(10))]);
        let fields = quote.insert_fields();
        assert_eq!(
            fields.get("TENDAYDUCONGTY_KHACH").unwrap(),
            "CÔNG TY KIỂM TRA"
        );
        assert_eq!(fields.get("MST_KHACH").unwrap(), "0123456789");
        assert_eq!(
            fields.get("DIACHIGIAOHANG_KHACH").unwrap(),
            "456 Đường Giao"
        );
        assert_eq!(fields.get("TONGGIA_QUANT").unwrap(), "1.800.000");
        assert!(!fields.contains_key("NGUOINHAN_KHACH"));
    }

    #[test]
    fn line_accepts_optional_product_link() -> Result<(), serde_json::Error> {
        let line: QuoteLine = serde_json::from_str(
            r#"{"product_name":"X","quantity":1,"unit_price":1000,"product_link":"https://example.com/x"}"#,
        )?;
        assert_eq!(line.product_link.as_deref(), Some("https://example.com/x"));
        assert_eq!(line.total(), 1000);
        Ok(())
    }

    #[test]
    fn rejects_non_http_product_links() {
        let mut sample = quote(vec![line(1, 1000, None)]);
        sample.lines[0].product_link = Some("javascript:alert(1)".into());
        assert!(sample.validate().is_err());
        sample.lines[0].product_link = Some("https://example.com/x".into());
        assert!(sample.validate().is_ok());
        sample.lines[0].product_link = None;
        assert!(sample.validate().is_ok());
    }

    #[test]
    fn format_vnd_groups_thousands() {
        assert_eq!(format_vnd(0), "0");
        assert_eq!(format_vnd(999), "999");
        assert_eq!(format_vnd(1_000), "1.000");
        assert_eq!(format_vnd(1_234_567), "1.234.567");
        assert_eq!(format_vnd(1_000_000_000), "1.000.000.000");
    }
}
