//! The names, paths and bodies of the API's published description (v2).
//!
//! Each JSON sample holds what the API sends for the fields the crate knows. A sample that survives
//! decoding and encoding unchanged proves that every name and type in it is right.

mod mock_server;

use mock_server::MockApi;
use mockito::Matcher;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use spiris::endpoints::approvals::ApprovalAction;
use spiris::endpoints::fiscal_years::OpeningBalance;
use spiris::*;

fn assert_round_trip<T: Serialize + DeserializeOwned>(api: Value) -> T {
    let decoded: T = serde_json::from_value(api.clone()).expect("the API's JSON should decode");
    assert_same_json(serde_json::to_value(&decoded).unwrap(), api);
    decoded
}

/// The `decimal` feature writes amounts as text instead of numbers, so only names are compared then.
fn assert_same_json(actual: Value, api: Value) {
    if cfg!(feature = "decimal") {
        assert_eq!(names_only(actual), names_only(api));
    } else {
        assert_eq!(actual, api);
    }
}

fn names_only(json: Value) -> Value {
    match json {
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| (name, names_only(value)))
            .collect(),
        Value::Array(items) => items.into_iter().map(names_only).collect(),
        _ => Value::Null,
    }
}

fn page_of(data: Value, current_page: u32, pages: u32) -> String {
    json!({
        "Data": data,
        "Meta": {
            "CurrentPage": current_page,
            "PageSize": 50,
            "TotalNumberOfPages": pages,
            "TotalNumberOfResults": 120,
            "ServerTimeUtc": "2026-01-31T12:00:00Z"
        }
    })
    .to_string()
}

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

// =============================================================================
// Field names
// =============================================================================

#[test]
fn test_customer_names() {
    let customer: Customer = assert_round_trip(json!({
        "Id": "c1", "CustomerNumber": "1", "CorporateIdentityNumber": "556677-8899", "Name": "Acme",
        "EmailAddress": "info@acme.se", "Telephone": "08-1", "MobilePhone": "070-1", "WwwAddress": "acme.se",
        "InvoiceAddress1": "Storgatan 1", "InvoiceAddress2": "Box 1", "InvoicePostalCode": "111 22",
        "InvoiceCity": "Stockholm", "InvoiceCountryCode": "SE",
        "DeliveryAddress1": "Lagergatan 2", "DeliveryAddress2": "Port 3", "DeliveryPostalCode": "222 33",
        "DeliveryCity": "Lund", "DeliveryCountryCode": "SE",
        "IsActive": true, "IsPrivatePerson": false, "ChangedUtc": "2026-01-31T12:00:00Z"
    }));
    assert_eq!(customer.email, some("info@acme.se"));
    assert_eq!(customer.phone, some("08-1"));
    assert_eq!(customer.website, some("acme.se"));
    assert!(customer.modified_utc.is_some());
    let invoice_address = customer.invoice_address.unwrap();
    assert_eq!(invoice_address.address1, some("Storgatan 1"));
    assert_eq!(invoice_address.city, some("Stockholm"));
    assert_eq!(
        customer.delivery_address.unwrap().postal_code,
        some("222 33")
    );
}

#[test]
fn test_customer_without_address() {
    let customer: Customer = assert_round_trip(
        json!({"Id": "c1", "InvoiceCity": "Lund", "InvoicePostalCode": "222 33"}),
    );
    assert!(customer.delivery_address.is_none());
    assert_eq!(customer.invoice_address.unwrap().city, some("Lund"));
}

#[test]
fn test_invoice_names() {
    assert_round_trip::<Invoice>(json!({
        "Id": "i1", "InvoiceNumber": 1001, "CustomerId": "c1", "InvoiceDate": "2026-01-31T00:00:00Z",
        "DueDate": "2026-02-28T00:00:00Z", "DeliveryDate": "2026-01-30T00:00:00Z", "CurrencyCode": "SEK",
        "Rows": [{
            "Id": "r1", "ArticleId": "a1", "Text": "Work", "UnitPrice": 100.5, "Quantity": 2.5,
            "DiscountPercentage": 10.0, "Amount": 226.13
        }],
        "TotalAmount": 226.13, "TotalVatAmount": 56.53,
        "CreatedUtc": "2026-01-31T12:00:00Z", "ModifiedUtc": "2026-01-31T12:00:00Z"
    }));
}

#[test]
fn test_customer_invoice_draft_names() {
    assert_round_trip::<CustomerInvoiceDraft>(json!({
        "Id": "d1", "CustomerId": "c1", "InvoiceDate": "2026-01-31T00:00:00Z", "InvoiceCurrencyCode": "EUR",
        "Rows": [{"Id": "r1", "Text": "Work", "VatRateId": "v1", "Amount": 226.13}],
        "TotalAmount": 226.13, "TotalVatAmount": 56.53, "YourReference": "A", "OurReference": "B",
        "CreatedUtc": "2026-01-31T12:00:00Z"
    }));
}

#[test]
fn test_article_names() {
    let article: Article = assert_round_trip(json!({
        "Id": "a1", "Number": "ART-1", "Name": "Hour", "UnitAbbreviation": "tim", "NetPrice": 1200.5,
        "PurchasePrice": 800.5, "IsActive": true,
        "CreatedUtc": "2026-01-31T12:00:00Z", "ChangedUtc": "2026-01-31T12:00:00Z"
    }));
    assert_eq!(article.article_number, some("ART-1"));
    assert_eq!(article.unit, some("tim"));
    assert_eq!(article.sales_price, Some(mock_server::money(1200.5)));
    assert!(article.modified_utc.is_some());
}

#[test]
fn test_ledger_and_payment_names() {
    assert_round_trip::<CustomerLedgerItem>(json!({
        "Id": "l1", "CustomerId": "c1", "TotalAmountInvoiceCurrency": 99.5, "CurrencyCode": "SEK",
        "PaymentReferenceNumber": "123", "VoucherId": "v1"
    }));
    let payment: InvoicePayment = assert_round_trip(json!({
        "PaymentAmount": 99.5, "PaymentDate": "2026-01-31T00:00:00Z", "CompanyBankAccountId": "b1",
        "Reference": "123"
    }));
    assert_eq!(payment.bank_account_id, some("b1"));
    assert_eq!(payment.payment_reference_number, some("123"));
}

#[test]
fn test_supplier_names() {
    let supplier: Supplier = assert_round_trip(json!({
        "Id": "s1", "SupplierNumber": "1", "Name": "Paper AB", "EmailAddress": "info@paper.se",
        "Telephone": "08-1", "MobilePhone": "070-1", "WwwAddress": "paper.se", "Address1": "Storgatan 1",
        "PostalCode": "111 22", "City": "Stockholm", "CountryCode": "SE", "BankAccountNumber": "1",
        "BankgiroNumber": "123-4567", "PlusgiroNumber": "12-3", "IsActive": true
    }));
    assert_eq!(supplier.email, some("info@paper.se"));
    assert_eq!(supplier.address.unwrap().city, some("Stockholm"));
    assert_eq!(supplier.bank_giro_number, some("123-4567"));
    assert_eq!(supplier.plus_giro_number, some("12-3"));
}

#[test]
fn test_supplier_invoice_names() {
    assert_round_trip::<SupplierInvoice>(json!({
        "Id": "i1", "SupplierId": "s1", "InvoiceNumber": "F-1",
        "Rows": [{
            "Id": "r1", "AccountNumber": 4010, "TransactionText": "Paper", "VatAmount": 25.5,
            "VatCodeId": "v1", "CostCenterItemId1": "k1", "ProjectId": "p1"
        }],
        "TotalAmount": 125.5, "Vat": 25.5, "PaymentDate": "2026-01-31T00:00:00Z", "OcrNumber": "1"
    }));
}

#[test]
fn test_accounting_names() {
    assert_round_trip::<Account>(json!({
        "Number": "1930", "Name": "Bank", "Type": 1, "VatCodeId": "v1", "FiscalYearId": "f1", "IsActive": true
    }));
    assert_round_trip::<AccountBalance>(
        json!({"AccountNumber": 1930, "AccountName": "Bank", "Balance": 99.5}),
    );
    assert_round_trip::<AccountType>(json!({"Type": 1, "TypeDescription": "Assets"}));
    let year: FiscalYear = assert_round_trip(json!({
        "Id": "f1", "StartDate": "2026-01-01T00:00:00Z", "EndDate": "2026-12-31T00:00:00Z",
        "IsLockedForAccounting": true, "BookkeepingMethod": 1
    }));
    assert_eq!(year.is_locked, Some(true));
    let voucher: Voucher = assert_round_trip(json!({
        "Id": "v1", "NumberAndNumberSeries": "A12", "VoucherDate": "2026-01-31T00:00:00Z", "VoucherType": 2,
        "VoucherText": "Rent",
        "Rows": [{
            "AccountNumber": 1930, "DebitAmount": 99.5, "CreditAmount": 0.0, "TransactionText": "Rent",
            "CostCenterItemId1": "k1", "ProjectId": "p1"
        }]
    }));
    assert_eq!(voucher.voucher_number, some("A12"));
    assert_eq!(voucher.rows[0].cost_center_item_id, some("k1"));
}

#[test]
fn test_bank_and_project_names() {
    let account: BankAccount = assert_round_trip(json!({
        "Id": "b1", "Name": "Business", "Bban": "1234", "Iban": "SE1", "LedgerAccountNumber": 1930,
        "CurrencyCode": "SEK", "IsDefaultChequeAccount": true, "IsActive": true
    }));
    assert_eq!(account.account_number, some("1234"));
    assert_eq!(account.is_default, Some(true));
    let ongoing: Project =
        assert_round_trip(json!({"Id": "p1", "Number": "7", "Name": "Barn", "Status": 1}));
    assert_eq!(ongoing.project_number, some("7"));
    assert_eq!(ongoing.is_completed, Some(false));
    let finished: Project = assert_round_trip(json!({"Id": "p1", "Status": 2}));
    assert_eq!(finished.is_completed, Some(true));
    assert_round_trip::<ForeignPaymentCode>(json!({"Code": 101, "Description": "Goods"}));
}

#[test]
fn test_order_and_quotation_names() {
    assert_round_trip::<Order>(json!({
        "Id": "o1", "Number": 12, "CustomerId": "c1", "OrderDate": "2026-01-31T00:00:00Z", "CurrencyCode": "SEK",
        "Rows": [{"Id": "r1", "Text": "Work", "UnitPrice": 100.5, "Quantity": 2.5, "DeliveredQuantity": 0.5}],
        "Amount": 226.13, "VatAmount": 56.53, "Status": 2
    }));
    assert_round_trip::<Quotation>(json!({
        "Id": "q1", "Number": 12, "CustomerId": "c1", "QuoteDate": "2026-01-31T00:00:00Z",
        "DueDate": "2026-02-28T00:00:00Z", "CurrencyCode": "SEK", "Rows": [{"Id": "r1", "Text": "Work"}],
        "TotalAmount": 226.13, "VatAmount": 56.53, "Status": 1
    }));
}

#[test]
fn test_document_and_message_names() {
    let link = json!({"AttachmentIds": ["a1", "a2"], "DocumentId": "d1", "DocumentType": 3});
    assert_round_trip::<AttachmentLink>(link);
    let document: Document = assert_round_trip(json!({"Id": "d1", "Type": 11}));
    assert_eq!(document.document_type, Some(11));
    let message: Message =
        assert_round_trip(json!({"Id": "m1", "Text": "Hi", "CreatedUtc": "2026-01-31T12:00:00Z"}));
    assert_eq!(message.content, some("Hi"));
}

#[test]
fn test_settings_names() {
    let settings: CompanySettings = assert_round_trip(json!({
        "Name": "Acme", "CorporateIdentityNumber": "556677-8899", "Address1": "Storgatan 1", "Address2": "Box 1",
        "PostalCode": "111 22", "City": "Stockholm", "Email": "info@acme.se", "Phone": "08-1",
        "Website": "acme.se", "CurrencyCode": "SEK", "CountryCode": "SE"
    }));
    assert_eq!(settings.company_name, some("Acme"));
    assert_eq!(settings.address.unwrap().city, some("Stockholm"));
    assert_eq!(settings.country_code, some("SE"));
    let country: Country =
        assert_round_trip(json!({"Code": "SE", "Name": "Sverige", "NameEnglish": "Sweden"}));
    assert_eq!(country.english_name, some("Sweden"));
    let terms: TermsOfPayment = assert_round_trip(
        json!({"Id": "t1", "Name": "30", "NumberOfDays": 30, "TermsOfPaymentTypeId": 1}),
    );
    assert_eq!(terms.terms_of_payment_type, Some(1));
}

#[test]
fn test_request_type_names() {
    let address = Address {
        address1: some("Storgatan 1"),
        ..Default::default()
    };
    let customer = CustomerCreate::new("Acme".to_string())
        .email("info@acme.se".to_string())
        .phone("08-1".to_string())
        .website("acme.se".to_string())
        .invoice_address(address.clone())
        .delivery_address(address.clone());
    let expected = json!({
        "Name": "Acme", "EmailAddress": "info@acme.se", "Telephone": "08-1", "WwwAddress": "acme.se",
        "InvoiceAddress1": "Storgatan 1", "DeliveryAddress1": "Storgatan 1"
    });
    assert_same_json(serde_json::to_value(&customer).unwrap(), expected.clone());
    let update = CustomerUpdate::new()
        .name("Acme".to_string())
        .email("info@acme.se".to_string())
        .phone("08-1".to_string())
        .website("acme.se".to_string())
        .invoice_address(address.clone())
        .delivery_address(address);
    assert_same_json(serde_json::to_value(&update).unwrap(), expected.clone());

    let expected = json!({"Name": "Hour", "Number": "ART-1", "NetPrice": 1200.5});
    let article = ArticleCreate::new("Hour".to_string())
        .article_number("ART-1".to_string())
        .sales_price(mock_server::money(1200.5));
    assert_same_json(serde_json::to_value(&article).unwrap(), expected.clone());
    let update = ArticleUpdate::new()
        .name("Hour".to_string())
        .article_number("ART-1".to_string())
        .sales_price(mock_server::money(1200.5));
    assert_same_json(serde_json::to_value(&update).unwrap(), expected.clone());
}

#[test]
fn test_rows_may_be_null() {
    assert!(
        serde_json::from_str::<CustomerInvoiceDraft>(r#"{"Rows": null}"#)
            .unwrap()
            .rows
            .is_empty()
    );
    assert!(serde_json::from_str::<SupplierInvoice>(r#"{"Rows": null}"#)
        .unwrap()
        .rows
        .is_empty());
    assert!(serde_json::from_str::<Order>(r#"{"Rows": null}"#)
        .unwrap()
        .rows
        .is_empty());
    assert!(serde_json::from_str::<Quotation>(r#"{"Rows": null}"#)
        .unwrap()
        .rows
        .is_empty());
}

// =============================================================================
// Paging and query parameters
// =============================================================================

#[tokio::test]
async fn test_page_metadata_as_the_api_sends_it() {
    let mut api = MockApi::new().await;
    let _first = api.mock_get("/customers", &page_of(json!([{"Id": "c1"}]), 1, 3));
    let _last = api.mock_get("/suppliers", &page_of(json!([]), 3, 3));

    let first = api.client.customers().list(None).await.unwrap().meta;
    assert_eq!(first.total_pages, 3);
    assert_eq!(first.total_count, 120);
    assert!(first.has_next_page);
    assert!(!first.has_previous_page);
    let last = api.client.suppliers().list(None).await.unwrap().meta;
    assert!(!last.has_next_page);
    assert!(last.has_previous_page);
}

#[tokio::test]
async fn test_query_parameters_start_with_a_dollar_sign() {
    let mut api = MockApi::new().await;
    let mock = api
        .server
        .mock("GET", "/customers")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("$filter".into(), "IsActive eq true".into()),
            Matcher::UrlEncoded("$select".into(), "Id,Name".into()),
            Matcher::UrlEncoded("$page".into(), "2".into()),
            Matcher::UrlEncoded("$pagesize".into(), "10".into()),
        ]))
        .with_body(page_of(json!([]), 2, 3))
        .create();

    let query = QueryParams::new()
        .filter("IsActive eq true")
        .select("Id,Name");
    let paging = PaginationParams::new().page(2).pagesize(10);
    api.client
        .customers()
        .search(query, Some(paging))
        .await
        .unwrap();
    mock.assert();
}

#[cfg(feature = "stream")]
#[tokio::test]
async fn test_stream_walks_every_page_from_the_first() {
    use futures::TryStreamExt;

    let mut api = MockApi::new().await;
    let mocks: Vec<_> = (1..=3)
        .map(|page| {
            api.server
                .mock("GET", "/customers")
                .match_query(Matcher::UrlEncoded("$page".into(), page.to_string()))
                .with_body(page_of(json!([{"Id": format!("c{page}")}]), page, 3))
                .create()
        })
        .collect();

    let customers: Vec<Customer> = api
        .client
        .customers()
        .list_stream()
        .try_collect()
        .await
        .unwrap();
    let ids: Vec<_> = customers.into_iter().filter_map(|c| c.id).collect();
    assert_eq!(ids, ["c1", "c2", "c3"]);
    mocks.iter().for_each(|mock| mock.assert());
}

// =============================================================================
// Paths and bodies
// =============================================================================

#[tokio::test]
async fn test_approval_body_and_answer() {
    let mut api = MockApi::new().await;
    let approved = api
        .server
        .mock("PUT", "/approval/vatreport/r1")
        .match_body(Matcher::Json(json!({"DocumentApprovalStatus": 1})))
        .with_body(r#"{"Id": "r1", "DocumentApprovalStatus": 1}"#)
        .create();
    let rejected = api
        .server
        .mock("PUT", "/approval/supplierinvoice/i1")
        .match_body(Matcher::Json(
            json!({"DocumentApprovalStatus": 2, "RejectionMessage": "Wrong amount"}),
        ))
        .with_body(r#"{"DocumentId": "i1", "DocumentApprovalStatus": 2}"#)
        .create();

    let approval = ApprovalAction {
        is_approved: Some(true),
        ..Default::default()
    };
    api.client
        .approvals()
        .approve_vat_report("r1", &approval)
        .await
        .unwrap();
    let rejection = ApprovalAction {
        is_approved: Some(false),
        comment: some("Wrong amount"),
    };
    api.client
        .approvals()
        .approve_supplier_invoice("i1", &rejection)
        .await
        .unwrap();
    approved.assert();
    rejected.assert();
}

#[tokio::test]
async fn test_register_payment_accepts_the_payment_as_answer() {
    let mut api = MockApi::new().await;
    let customer = api.mock_post(
        "/customerinvoices/i1/payments",
        r#"{"PaymentAmount": 99.5}"#,
    );
    let supplier = api.mock_post(
        "/supplierinvoices/i1/payments",
        r#"{"PaymentAmount": 99.5}"#,
    );

    let payment = InvoicePayment::default();
    api.client
        .invoices()
        .register_payment("i1", &payment)
        .await
        .unwrap();
    api.client
        .supplier_invoices()
        .register_payment("i1", &payment)
        .await
        .unwrap();
    customer.assert();
    supplier.assert();
}

#[tokio::test]
async fn test_invoice_pdf_comes_from_print() {
    let mut api = MockApi::new().await;
    let _link = api.mock_get(
        "/customerinvoices/i1/pdf",
        r#"{"Url": "https://example.com/i1.pdf"}"#,
    );
    let _file = api.mock_get_bytes("/customerinvoices/i1/print", b"%PDF-1.7");

    let pdf = api.client.invoices().get_pdf("i1").await.unwrap();
    assert_eq!(pdf, b"%PDF-1.7");
}

#[tokio::test]
async fn test_convert_draft_sends_no_send_type() {
    let mut api = MockApi::new().await;
    let mock = api
        .server
        .mock("POST", "/customerinvoicedrafts/d1/convert")
        .match_body(Matcher::Json(json!({})))
        .with_status(201)
        .with_body(r#"{"Id": "i1", "Rows": []}"#)
        .create();

    #[allow(deprecated)]
    let options = ConvertDraftOptions { send_type: Some(1) };
    let invoice = api
        .client
        .customer_invoice_drafts()
        .convert("d1", Some(options))
        .await
        .unwrap();
    assert_eq!(invoice.id, some("i1"));
    mock.assert();
}

#[tokio::test]
async fn test_opening_balances_come_in_pages() {
    let mut api = MockApi::new().await;
    let _pages: Vec<_> = (1..=2)
        .map(|page| {
            let data = json!([{"Name": "Bank", "Number": 1929 + page, "Balance": 99.5}]);
            api.server
                .mock("GET", "/fiscalyears/openingbalances")
                .match_query(Matcher::UrlEncoded("$page".into(), page.to_string()))
                .with_body(page_of(data, page, 2))
                .create()
        })
        .collect();

    let balances = api
        .client
        .fiscal_years()
        .get_opening_balances()
        .await
        .unwrap();
    assert_eq!(balances.len(), 2);
    let sent = serde_json::to_value::<&[OpeningBalance]>(&balances).unwrap();
    assert_eq!(
        sent,
        json!([{"AccountNumber": 1930, "Balance": 99.5}, {"AccountNumber": 1931, "Balance": 99.5}])
    );
}

#[tokio::test]
async fn test_send_einvoice_names_the_send_type() {
    let mut api = MockApi::new().await;
    let mock = api
        .server
        .mock("POST", "/customerinvoices/i1/einvoice")
        .match_body(Matcher::Json(json!({"SendType": 1})))
        .create();

    api.client.invoices().send_einvoice("i1").await.unwrap();
    mock.assert();
}

#[tokio::test]
async fn test_standard_accounts_keep_their_number_and_kind() {
    let mut api = MockApi::new().await;
    let rows = json!([{"AccountType": "Rounding", "AccountNumber": 3740}]);
    let _mock = api.mock_get("/accounts/standardaccounts", &page_of(rows, 1, 1));

    let accounts = api.client.accounts().get_standard_accounts().await.unwrap();
    assert_eq!(accounts.data[0].account_number, some("3740"));
    assert_eq!(accounts.data[0].name, some("Rounding"));
    assert_eq!(accounts.meta.total_pages, 1);
}
