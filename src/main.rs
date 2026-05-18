use actix_web::{get, post, web, App, HttpServer, Responder, HttpResponse};
use actix_files as af;
use std::collections::HashMap;
use std::fs;
use rusqlite::{Connection, Result, params};
use serde::{Deserialize, Serialize};
use reqwest;
use serde_json;
use chrono::Datelike; // For .year() method
use chrono::Utc;      // For Utc::now()

// --- User Authentication Logic ---
fn get_users() -> HashMap<String, String> {
    let mut users = HashMap::new();
    users.insert("user1".to_string(), "pass1".to_string());
    users.insert("user2".to_string(), "pass2".to_string());
    users
}

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
}

#[get("/login_form")]
async fn login_form() -> impl Responder {
    match fs::read_to_string("./templates/login.html") {
        Ok(html_content) => HttpResponse::Ok().content_type("text/html").body(html_content),
        Err(_) => HttpResponse::InternalServerError().body("Failed to load login form."),
    }
}

#[post("/login")]
async fn login(form: web::Form<LoginForm>) -> impl Responder {
    let users = get_users();
    if let Some(password) = users.get(&form.username) {
        if password == &form.password {
            return HttpResponse::Found()
                .append_header(("Location", "/dashboard"))
                .finish();
        }
    }
    match fs::read_to_string("./templates/login_failed.html") {
        Ok(html_content) => HttpResponse::Unauthorized().content_type("text/html").body(html_content),
        Err(_) => HttpResponse::InternalServerError().body("Failed to load login failed page."),
    }
}

// --- Database Logic for Editable Data ---

#[derive(Debug, Serialize, Deserialize)]
struct Item {
    id: i32,
    name: String,
    value: String,
}

// World Bank Population Data Struct
#[derive(Debug, Serialize, Deserialize, Clone)]
struct WorldBankPopulationData {
    id: Option<i32>,
    country_id: String,
    country_name: String,
    date: String,
    value: Option<f64>,
}

// Helper struct for parsing World Bank API response
#[derive(Debug, Serialize, Deserialize)]
struct WorldBankApiResponse {
    #[serde(rename = "country")]
    country: WorldBankApiCountry,
    date: String,
    value: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
struct WorldBankApiCountry {
    #[serde(rename = "id")]
    id: String,
    #[serde(rename = "value")]
    value: String,
}


// Initialize the SQLite database
fn init_db() -> Result<()> {
    let conn = Connection::open("datamakale.db")?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            value TEXT NOT NULL
        )",
        [],
    )?;
    // Table for World Bank Population Data
    conn.execute(
        "CREATE TABLE IF NOT EXISTS world_bank_population (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            country_id TEXT NOT NULL,
            country_name TEXT NOT NULL,
            date TEXT NOT NULL,
            value REAL
        )",
        [],
    )?;
    Ok(())
}

// Get all items from the database
fn get_all_items() -> Result<Vec<Item>> {
    let conn = Connection::open("datamakale.db")?;
    let mut stmt = conn.prepare("SELECT id, name, value FROM items")?;
    let item_iter = stmt.query_map([], |row| {
        Ok(Item {
            id: row.get(0)?,
            name: row.get(1)?,
            value: row.get(2)?,
        })
    })?;

    let mut items = Vec::new();
    for item in item_iter {
        items.push(item?);
    }
    Ok(items)
}

// Add a new item to the database
fn add_item_to_db(name: &str, value: &str) -> Result<()> {
    let conn = Connection::open("datamakale.db")?;
    conn.execute(
        "INSERT INTO items (name, value) VALUES (?1, ?2)",
        [name, value],
    )?;
    Ok(())
}

// Delete an item from the database by ID
fn delete_item_from_db(id: i32) -> Result<()> {
    let conn = Connection::open("datamakale.db")?;
    conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
    Ok(())
}

// --- World Bank Data Fetching and DB Storage ---

// Add/Update World Bank data in DB
fn add_world_bank_data_to_db(data: &WorldBankPopulationData) -> Result<()> {
    let conn = Connection::open("datamakale.db")?;
    conn.execute(
        "INSERT INTO world_bank_population (country_id, country_name, date, value) VALUES (?1, ?2, ?3, ?4)",
        params![data.country_id, data.country_name, data.date, data.value],
    )?;
    Ok(())
}

// Fetch World Bank Population Data for a range of years and store in DB
async fn fetch_and_store_world_bank_data() -> Result<(), Box<dyn std::error::Error>> {
    let current_year = Utc::now().year(); // Use Utc::now()
    let start_year = current_year - 20; // Fetch data for last 20 years
    let url = format!("http://api.worldbank.org/v2/country/all/indicator/SP.POP.TOTL?format=json&date={}:{}&per_page=20000", start_year, current_year); // Increased per_page

    let response = reqwest::get(&url).await?.json::<serde_json::Value>().await?;

    // World Bank API returns an array where the first element is metadata, second is the actual data
    if let Some(data_array) = response.as_array().and_then(|arr| arr.get(1)).and_then(|val| val.as_array()) {
        for item in data_array {
            let parsed_item: WorldBankApiResponse = serde_json::from_value(item.clone())?;
            let population_data = WorldBankPopulationData {
                id: None,
                country_id: parsed_item.country.id,
                country_name: parsed_item.country.value,
                date: parsed_item.date,
                value: parsed_item.value,
            };
            // Only insert if value is not null and date is valid
            if population_data.value.is_some() && population_data.date.parse::<i32>().is_ok() {
                if let Err(e) = add_world_bank_data_to_db(&population_data) {
                    eprintln!("Error saving World Bank data to DB: {}", e);
                }
            }
        }
    }
    Ok(())
}

// Get all World Bank data from the database
fn get_all_world_bank_data_from_db() -> Result<Vec<WorldBankPopulationData>> {
    let conn = Connection::open("datamakale.db")?;
    let mut stmt = conn.prepare("SELECT id, country_id, country_name, date, value FROM world_bank_population")?;
    let data_iter = stmt.query_map([], |row| {
        Ok(WorldBankPopulationData {
            id: row.get(0)?,
            country_id: row.get(1)?,
            country_name: row.get(2)?,
            date: row.get(3)?,
            value: row.get(4)?,
        })
    })?;

    let mut all_data = Vec::new();
    for data_item in data_iter {
        all_data.push(data_item?);
    }
    Ok(all_data)
}

// Get specific World Bank data for chart (e.g., population trend for a few countries)
fn get_chart_data() -> Result<Vec<WorldBankPopulationData>> {
    let conn = Connection::open("datamakale.db")?;
    // Countries: Turkey (TR), United States (US), China (CN), India (IN), Germany (DE)
    let mut stmt = conn.prepare(
        "SELECT id, country_id, country_name, date, value FROM world_bank_population
         WHERE country_id IN ('TR', 'US', 'CN', 'IN', 'DE') AND value IS NOT NULL
         ORDER BY country_name, date ASC" // Order by country and then by date for line chart
    )?;
    let data_iter = stmt.query_map([], |row| {
        Ok(WorldBankPopulationData {
            id: row.get(0)?,
            country_id: row.get(1)?,
            country_name: row.get(2)?,
            date: row.get(3)?,
            value: row.get(4)?,
        })
    })?;

    let mut chart_data = Vec::new();
    for data_item in data_iter {
        chart_data.push(data_item?);
    }
    Ok(chart_data)
}


// --- Root URL Chart Page ---
#[get("/")]
async fn index() -> impl Responder {
    let chart_data_result = get_chart_data();

    let mut html_content = match fs::read_to_string("./templates/chart.html") {
        Ok(content) => content,
        Err(_) => return HttpResponse::InternalServerError().body("Could not load chart template."),
    };

    let chart_data_json = match chart_data_result {
        Ok(data) => serde_json::to_string(&data).unwrap_or_else(|_| "[]".to_string()),
        Err(e) => {
            eprintln!("Error getting chart data: {}", e);
            "[]".to_string()
        }
    };

    html_content = html_content.replace("<!-- CHART_DATA_PLACEHOLDER -->", &chart_data_json);

    HttpResponse::Ok().content_type("text/html").body(html_content)
}


// --- Dashboard and CRUD Routes ---

#[get("/dashboard")]
async fn dashboard() -> impl Responder {
    let local_items_result = get_all_items();
    let world_bank_data_result = get_all_world_bank_data_from_db();

    let mut html_content = match fs::read_to_string("./templates/dashboard.html") {
        Ok(content) => content,
        Err(_) => return HttpResponse::InternalServerError().body("Could not load dashboard template."),
    };

    // Process local editable items
    let local_items_html = match local_items_result {
        Ok(items) => items.into_iter().map(|item| {
            format!(
                r#"
                <tr>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{}</td>
                    <td>
                        <form action="/delete_item" method="post" style="display:inline;">
                            <input type="hidden" name="id" value="{}">
                            <button type="submit">Sil</button>
                        </form>
                    </td>
                </tr>
                "#,
                item.id, item.name, item.value, item.id
            )
        }).collect::<String>(),
        Err(e) => format!("<tr><td colspan='4'>Error loading local items: {}</td></tr>", e),
    };
    html_content = html_content.replace("<!-- LOCAL_ITEMS_PLACEHOLDER -->", &local_items_html);


    // Process World Bank data from DB
    let world_bank_data_html = match world_bank_data_result {
        Ok(data_items) => data_items.into_iter().map(|data_item| {
            format!(
                r#"
                <tr>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{}</td>
                </tr>
                "#,
                data_item.id.unwrap_or_default(),
                data_item.country_name,
                data_item.date,
                data_item.value.map_or("N/A".to_string(), |v| format!("{:.0}", v)),
                format!(
                    r#"
                    <form action="/delete_world_bank_data" method="post" style="display:inline;">
                        <input type="hidden" name="id" value="{}">
                        <button type="submit">Sil</button>
                    </form>
                    "#,
                    data_item.id.unwrap_or_default()
                )
            )
        }).collect::<String>(),
        Err(e) => format!("<tr><td colspan='5'>Error loading World Bank data from DB: {}</td></tr>", e),
    };
    html_content = html_content.replace("<!-- EXTERNAL_DATA_PLACEHOLDER -->", &world_bank_data_html);


    HttpResponse::Ok().content_type("text/html").body(html_content)
}

#[derive(Deserialize)]
struct AddItemForm {
    name: String,
    value: String,
}

#[post("/add_item")]
async fn add_item(form: web::Form<AddItemForm>) -> impl Responder {
    match add_item_to_db(&form.name, &form.value) {
        Ok(_) => HttpResponse::Found().append_header(("Location", "/dashboard")).finish(),
        Err(e) => HttpResponse::InternalServerError().body(format!("Failed to add item: {}", e)),
    }
}

#[derive(Deserialize)]
struct DeleteItemForm {
    id: i32,
}

#[post("/delete_item")]
async fn delete_item(form: web::Form<DeleteItemForm>) -> impl Responder {
    match delete_item_from_db(form.id) {
        Ok(_) => HttpResponse::Found().append_header(("Location", "/dashboard")).finish(),
        Err(e) => HttpResponse::InternalServerError().body(format!("Failed to delete item: {}", e)),
    }
}

#[post("/delete_world_bank_data")]
async fn delete_world_bank_data(form: web::Form<DeleteItemForm>) -> impl Responder {
    let conn = Connection::open("datamakale.db");
    match conn {
        Ok(conn) => {
            match conn.execute("DELETE FROM world_bank_population WHERE id = ?1", [form.id]) {
                Ok(_) => HttpResponse::Found().append_header(("Location", "/dashboard")).finish(),
                Err(e) => HttpResponse::InternalServerError().body(format!("Failed to delete World Bank data: {}", e)),
            }
        },
        Err(e) => HttpResponse::InternalServerError().body(format!("Failed to open database: {}", e)),
    }
}


#[actix_web::main]
async fn main() -> std::io::Result<()> {
    if let Err(e) = init_db() {
        eprintln!("Failed to initialize database: {}", e);
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "DB init failed"));
    }

    match fetch_and_store_world_bank_data().await {
        Ok(_) => println!("World Bank population data fetched and stored successfully."),
        Err(e) => eprintln!("Failed to fetch and store World Bank data: {}", e),
    }

    HttpServer::new(|| {
        App::new()
            .service(af::Files::new("/static", "./static").show_files_listing())
            .service(index)
            .service(login_form)
            .service(login)
            .service(dashboard)
            .service(add_item)
            .service(delete_item)
            .service(delete_world_bank_data)
    })
        .bind(("127.0.0.1", 8080))?
        .run()
        .await
}