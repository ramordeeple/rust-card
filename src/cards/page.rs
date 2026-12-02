use super::Card;
use crate::app::error::{ApiError, Result};
use serde_json::{Value, json};

pub(super) struct Page {
    pub number: i32,
    pub size: i32,
    sorted: bool,
}

impl Page {
    pub fn new(number: i32, size: Option<i32>, sorted: bool) -> Self {
        Self {
            number: number.max(0),
            size: size.filter(|s| *s > 0).unwrap_or(20).min(2000),
            sorted,
        }
    }
    pub fn offset(&self) -> i64 {
        i64::from(self.size) * i64::from(self.number)
    }
    pub fn response(&self, rows: Vec<Card>, total: i64) -> Value {
        let pages = (total + i64::from(self.size) - 1) / i64::from(self.size);
        let sort = json!({"sorted":self.sorted,"unsorted":!self.sorted,"empty":!self.sorted});
        json!({
            "content": rows,
            "number": self.number,
            "size": self.size,
            "totalElements": total,
            "totalPages": pages,
            "numberOfElements": rows.len(),
            "first": self.number==0,
            "last": i64::from(self.number)+1>=pages,
            "empty": rows.is_empty(),
            "sort": sort,
            "pageable": {"pageNumber":self.number,"pageSize":self.size,"offset":self.offset(),"paged":true,"unpaged":false,"sort":sort}
        })
    }
}

pub(super) fn order_by(params: &[(String, String)]) -> Result<String> {
    let mut sort = Vec::new();
    for (_, value) in params.iter().filter(|(k, _)| k == "sort") {
        let mut fields: Vec<_> = value.split(',').collect();
        let direction = match fields.last().map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("desc") => {
                fields.pop();
                "DESC"
            }
            Some("asc") => {
                fields.pop();
                "ASC"
            }
            _ => "ASC",
        };
        for field in fields {
            let column = match field {
                "id" => "c.id",
                "balance" => "c.balance",
                "expiryMonth" => "c.expiry_month",
                "expiryYear" => "c.expiry_year",
                "last4" => "c.last4",
                "status" => "c.status",
                "ownerId" => "c.owner_id",
                "version" => "c.version",
                _ => return Err(ApiError::field("sort", "Unknown sort property")),
            };
            sort.push(format!("{column} {direction}"));
        }
    }
    sort.push("c.id ASC".into());
    Ok(sort.join(", "))
}
