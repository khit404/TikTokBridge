use sha2::Digest;
use url::Url;
use axum::{extract::{Query, State}, response::Html, routing::get, Router};
use std::{collections::HashMap, sync::Arc};
use tokio::{net::TcpListener, sync::{Mutex, oneshot}};
use std::io::{self, Write};
use std::process::{Command, Stdio};
use obws::{
    Client,
    requests::general::CallVendorRequest,
};
use serde_json::{json, Value};

async fn check_saved_session() {
    let Some(token) = load_session_token() else {
        println!("No saved TikTok session.");
        return;
    };

    let response = reqwest::Client::new()
        .post("https://tiktokbridge-auth.khits-sts.workers.dev/session")
        .json(&json!({ "session_token": token }))
        .send()
        .await;

    match response {
        Ok(response) => {
            let status = response.status();

            match response.json::<Value>().await {
                Ok(result)
                    if status.is_success()
                        && result.get("success").and_then(Value::as_bool) == Some(true) =>
                {
                    let name = result
                        .get("display_name")
                        .and_then(Value::as_str)
                        .unwrap_or("Unknown");

                    if let Err(error) = save_session_username(name) {
                        println!("Warning: Could not save username: {error}");
                    }
                    println!("TikTok session restored. Logged in as: {name}");
                }
                _ => println!("Saved TikTok session is invalid or expired. Login again with option 2."),
            }
        }
        Err(error) => println!("Could not verify saved TikTok session: {error}"),
    }
}

#[tokio::main]
async fn main() {
    println!("Checking saved TikTok login...");
    check_saved_session().await;

    let mut obs: Option<Client> = None;

    loop {
        let obs_status = match obs.as_ref() {
            Some(client) => match client.scenes().current_program_scene().await {
                Ok(_) => "Connected",
                Err(_) => "Disconnected",
            },
            None => "Disconnected",
        };

        println!("\n========================");
        println!("       TikTokBridge");
        println!("========================");
        let tiktok_status = if load_session_token().is_some() {
            format!("Logged in as {}", load_session_username().unwrap_or_else(|| "Unknown".into()))
        } else {
            "Not logged in".to_string()
        };

        println!("OBS: {obs_status}");
        println!("TikTok: {tiktok_status}");
        println!("\n[1] Connect to OBS");
        println!("[2] Login with TikTok");
        println!("[3] Check vertical stream");
        println!("[4] Start vertical stream");
        println!("[5] Stop vertical stream");
        println!("[6] Configure TikTok destination");
        println!("[7] Logout from TikTok");
        println!("[8] Exit");

        print!("\nSelect an option: ");
        io::stdout().flush().unwrap();

        let mut choice = String::new();
        io::stdin().read_line(&mut choice).unwrap();

        match choice.trim() {
            "1" => connect_obs(&mut obs).await,
            "2" => login_tiktok().await,
            "3" => {
                if let Some(client) = obs.as_ref() {
                    check_vertical(client).await;
                } else {
                    println!("Connect to OBS first (option 1).");
                }
            },
            "4" => {
                if let Some(client) = obs.as_ref() {
                    start_vertical(client).await;
                } else {
                    println!("Connect to OBS first (option 1).");
                }
            },
            "5" => {
                if let Some(client) = obs.as_ref() {
                    stop_vertical(client).await;
                } else {
                    println!("Connect to OBS first (option 1).");
                }
            },
            "6" => {
                if let Some(client) = obs.as_ref() {
                    configure_tiktok(client).await;
                } else {
                    println!("Connect to OBS first (option 1).");
                }
            },
            "404" => println!("\n  404-Linux x TikTokBridge\n  No bugs found. Only features not discovered yet.\n  u want perfection? do it urself.\n"),
            "7" => {
                print!("Are you sure you want to log out? (y/n): ");
                io::stdout().flush().unwrap();

                let mut confirmation = String::new();
                io::stdin().read_line(&mut confirmation).unwrap();

                match confirmation.trim().to_lowercase().as_str() {
                    "y" | "yes" => {
                        match logout_tiktok().await {
                            Ok(()) => println!("Logged out successfully."),
                            Err(error) => println!("Logout failed: {error}"),
                        }
                    }
                    "n" | "no" => println!("Logout cancelled."),
                    _ => println!("Please enter y or n. Logout cancelled."),
                }
            }
            "8" => {
                println!("Goodbye!");
                break;
            }
            _ => println!("Invalid option."),
        }
    }
}

fn get_password() -> Option<String> {
    match rpassword::prompt_password("OBS WebSocket password: ") {
        Ok(password) => Some(password),
        Err(error) => {
            println!("Could not read password: {error}");
            None
        }
    }
}

async fn connect_obs(obs: &mut Option<Client>) {
    println!("\nConnecting to OBS...");

    let Some(password) = get_password() else {
        return;
    };

    match Client::connect("127.0.0.1", 4455, Some(password)).await {
        Ok(client) => {
            println!("Connected to OBS!");
            match client.scenes().current_program_scene().await {
                Ok(scene) => println!("Current scene: {}", scene.id.name),
                Err(error) => println!("Could not read scene: {error}"),
            }
            *obs = Some(client);
        }
        Err(error) => println!("OBS connection failed: {error}"),
    }
}

async fn check_vertical(client: &Client) {
    println!("Checking Aitum Vertical...");

    let dimensions = json!({
        "width": 1080,
        "height": 1920
    });

    let request = CallVendorRequest {
        vendor_name: "aitum-vertical-canvas",
        request_type: "status",
        request_data: &dimensions,
    };

    match client
        .general()
        .call_vendor_request::<_, Value>(request)
        .await
    {
        Ok(response) => {
            let status = &response.response_data;

            println!("\n========== Vertical Status ==========");
            println!("API:             {}", if status["success"] == true { "Online" } else { "Error" });
            println!("Streaming:       {}", if status["streaming"] == true { "ACTIVE" } else { "Stopped" });
            println!("Recording:       {}", if status["recording"] == true { "Active" } else { "Stopped" });
            println!("Backtrack:       {}", if status["backtrack"] == true { "Active" } else { "Off" });
            println!("Virtual camera:  {}", if status["virtual_camera"] == true { "Active" } else { "Off" });
            println!("=====================================");
        }
        Err(error) => {
            println!("Aitum request failed: {error}");
        }
    }
}

async fn start_vertical(client: &Client) {
    println!("\nWARNING: This may start broadcasting to the destination configured in Aitum Vertical.");
    print!("Start vertical streaming? (y/N): ");
    io::stdout().flush().unwrap();

    let mut confirm = String::new();
    io::stdin().read_line(&mut confirm).unwrap();

    if !confirm.trim().eq_ignore_ascii_case("y") {
        println!("Cancelled.");
        return;
    }

    control_vertical(client, "start_streaming", "Starting").await;
}

async fn stop_vertical(client: &Client) {
    control_vertical(client, "stop_streaming", "Stopping").await;
}

async fn control_vertical(client: &Client, request_type: &str, action: &str) {
    println!("\n{action} Aitum Vertical...");

    let dimensions = json!({
        "width": 1080,
        "height": 1920
    });

    let request = CallVendorRequest {
        vendor_name: "aitum-vertical-canvas",
        request_type,
        request_data: &dimensions,
    };

    match client
        .general()
        .call_vendor_request::<_, Value>(request)
        .await
    {
        Ok(response) => {
            println!("\nAitum Vertical response:");
            println!(
                "{}",
                serde_json::to_string_pretty(&response.response_data)
                    .unwrap_or_default()
            );
        }
        Err(error) => println!("Aitum request failed: {error}"),
    }
}


async fn configure_tiktok(client: &Client) {
    println!("\nConfigure Aitum Vertical output 0 (TikTok)");

    print!("TikTok server URL: ");
    io::stdout().flush().unwrap();

    let mut server = String::new();
    if io::stdin().read_line(&mut server).is_err() || server.trim().is_empty() {
        println!("No server URL entered. Cancelled.");
        return;
    }
    let server = server.trim().to_string();

    let key = match rpassword::prompt_password("TikTok stream key (hidden): ") {
        Ok(key) if !key.trim().is_empty() => key,
        Ok(_) => {
            println!("No stream key entered. Cancelled.");
            return;
        }
        Err(error) => {
            println!("Could not read stream key: {error}");
            return;
        }
    };

    let server_data = json!({
        "width": 1080,
        "height": 1920,
        "index": 0,
        "stream_server": server
    });

    let server_request = CallVendorRequest {
        vendor_name: "aitum-vertical-canvas",
        request_type: "update_stream_server",
        request_data: &server_data,
    };

    match client.general().call_vendor_request::<_, Value>(server_request).await {
        Ok(response) if response.response_data["success"] == true => {
            println!("TikTok server URL configured.");
        }
        Ok(_) => {
            println!("Aitum could not update the server URL.");
            return;
        }
        Err(error) => {
            println!("Server update failed: {error}");
            return;
        }
    }

    let key_data = json!({
        "width": 1080,
        "height": 1920,
        "index": 0,
        "stream_key": key
    });

    let key_request = CallVendorRequest {
        vendor_name: "aitum-vertical-canvas",
        request_type: "update_stream_key",
        request_data: &key_data,
    };

    match client.general().call_vendor_request::<_, Value>(key_request).await {
        Ok(response) if response.response_data["success"] == true => {
            println!("TikTok stream key configured successfully.");
        }
        Ok(_) => println!("Aitum could not update the stream key."),
        Err(error) => println!("Stream key update failed: {error}"),
    }
}

fn generate_pkce() -> Result<(String, String), String> {
    let mut random = [0u8; 64];

    getrandom::fill(&mut random)
        .map_err(|e| format!("Random generation failed: {e}"))?;

    let verifier = random.iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    let digest = sha2::Sha256::digest(verifier.as_bytes());

    let challenge = digest.iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    Ok((verifier, challenge))
}

fn generate_state() -> Result<String, String> {
    let mut random = [0u8; 32];

    getrandom::fill(&mut random)
        .map_err(|e| format!("State generation failed: {e}"))?;

    Ok(random.iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[derive(Clone)]
struct OAuthState {
    expected_state: String,
    sender: Arc<Mutex<Option<oneshot::Sender<Result<String, String>>>>>,
}

async fn oauth_callback(
    State(state): State<OAuthState>,
    Query(params): Query<HashMap<String, String>>,
) -> Html<String> {
    let result = if let Some(error) = params.get("error") {
        Err(format!("TikTok authorization failed: {error}"))
    } else {
        match (params.get("state"), params.get("code")) {
            (Some(returned_state), Some(code))
                if returned_state == &state.expected_state =>
            {
                Ok(code.clone())
            }
            (Some(_), _) => Err("OAuth state did not match. Login rejected.".to_string()),
            _ => Err("TikTok callback did not include the required parameters.".to_string()),
        }
    };

    if let Some(sender) = state.sender.lock().await.take() {
        let _ = sender.send(result.clone());
    }

    let message = match result {
        Ok(_) => "TikTok authorization received. You can return to TikTokBridge.",
        Err(_) => "TikTok authorization could not be completed. Return to TikTokBridge.",
    };

    Html(format!("<!doctype html><html><body><h2>{message}</h2></body></html>"))
}

async fn login_tiktok() {
    println!("\nTikTok Login Kit");

    let config_path = format!("{}/.config/tiktokbridge/config", std::env::var("HOME").unwrap_or_default());
    let config = match std::fs::read_to_string(config_path) {
        Ok(config) => config,
        Err(error) => {
            println!("Could not read TikTokBridge config: {error}");
            return;
        }
    };

    let client_key = match config.lines()
        .find_map(|line| line.strip_prefix("client_key="))
        .map(str::trim)
        .filter(|key| !key.is_empty() && *key != "YOUR_TIKTOK_CLIENT_KEY")
    {
        Some(key) => key.to_string(),
        None => {
            println!("Client Key is missing from config.");
            return;
        }
    };

    if client_key.is_empty() {
        println!("Client Key cannot be empty.");
        return;
    }

    let (verifier, challenge) = match generate_pkce() {
        Ok(values) => values,
        Err(error) => {
            println!("{error}");
            return;
        }
    };

    let state_value = match generate_state() {
        Ok(value) => value,
        Err(error) => {
            println!("{error}");
            return;
        }
    };

    let (sender, receiver) = oneshot::channel();

    let callback_state = OAuthState {
        expected_state: state_value.clone(),
        sender: Arc::new(Mutex::new(Some(sender))),
    };

    let listener = match TcpListener::bind("127.0.0.1:3455").await {
        Ok(listener) => listener,
        Err(error) => {
            println!("Could not start callback listener: {error}");
            return;
        }
    };

    let app = Router::new()
        .route("/callback/", get(oauth_callback))
        .with_state(callback_state);

    let server = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("Callback server error: {error}");
        }
    });

    let mut auth_url = Url::parse("https://www.tiktok.com/v2/auth/authorize/")
        .unwrap();

    auth_url.query_pairs_mut()
        .append_pair("client_key", &client_key)
        .append_pair("scope", "user.info.basic")
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", "http://127.0.0.1:3455/callback/")
        .append_pair("state", &state_value)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");

    println!("Opening TikTok login in your browser...");

    if let Err(error) = open::that(auth_url.as_str()) {
        println!("Could not open browser: {error}");
        server.abort();
        return;
    }

    println!("Waiting for TikTok authorization...");

    match receiver.await {
        Ok(Ok(authorization_code)) => {
            println!("Authorization received. Contacting TikTokBridge backend...");

            let response = reqwest::Client::new()
                .post("https://tiktokbridge-auth.khits-sts.workers.dev/token")
                .json(&json!({
                    "code": authorization_code,
                    "code_verifier": verifier
                }))
                .send()
                .await;

            match response {
                Ok(response) => {
                    let status = response.status();

                    match response.json::<Value>().await {
                        Ok(result)
                            if status.is_success()
                                && result.get("success").and_then(Value::as_bool) == Some(true) =>
                        {
                            let display_name = result
                                .get("display_name")
                                .and_then(Value::as_str)
                                .unwrap_or("Unknown");

                            match result.get("session_token").and_then(Value::as_str) {
                                Some(token) => match save_session_token(token) {
                                    Ok(()) => {
                                        println!("TikTok login completed successfully!");
                                        println!("Logged in as: {display_name}");
                                        if let Err(error) = save_session_username(display_name) {
                                            println!("Warning: Could not save username: {error}");
                                        }
                                        println!("Session saved securely in your Linux keyring.");
                                    }
                                    Err(error) => {
                                        println!("TikTok login succeeded, but session saving failed: {error}");
                                    }
                                },
                                None => println!("Login succeeded, but Cloudflare did not return a session token."),
                            }
                        }
                        _ => println!("Token exchange failed (HTTP {status})."),
                    }
                }
                Err(error) => println!("Could not reach Cloudflare: {error}"),
            }
        }
        Ok(Err(error)) => println!("{error}"),
        Err(_) => println!("Callback channel closed unexpectedly."),
    }

    server.abort();
}

fn save_session_username(username: &str) -> Result<(), String> {
    let mut child = Command::new("secret-tool")
        .args(["store", "--label=TikTokBridge username", "application", "tiktokbridge_username"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not access Linux keyring: {e}"))?;

    child.stdin.take()
        .ok_or("Could not open keyring input")?
        .write_all(username.as_bytes())
        .map_err(|e| format!("Could not save username: {e}"))?;

    let output = child.wait_with_output()
        .map_err(|e| format!("Keyring process failed: {e}"))?;

    if !output.status.success() {
        return Err("Linux keyring rejected the username.".into());
    }

    Ok(())
}

fn load_session_username() -> Option<String> {
    let output = Command::new("secret-tool")
        .args(["lookup", "application", "tiktokbridge_username"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let username = String::from_utf8(output.stdout).ok()?;
    let username = username.trim();

    if username.is_empty() {
        None
    } else {
        Some(username.to_string())
    }
}

fn save_session_token(token: &str) -> Result<(), String> {
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=TikTokBridge",
            "application",
            "tiktokbridge",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not access Linux keyring: {e}"))?;

    child.stdin.take()
        .ok_or("Could not open keyring input")?
        .write_all(token.as_bytes())
        .map_err(|e| format!("Could not save session token: {e}"))?;

    let output = child.wait_with_output()
        .map_err(|e| format!("Keyring process failed: {e}"))?;

    if !output.status.success() {
        return Err("Linux keyring rejected the session token.".into());
    }

    Ok(())
}

fn load_session_token() -> Option<String> {
    let output = Command::new("secret-tool")
        .args(["lookup", "application", "tiktokbridge"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let token = String::from_utf8(output.stdout).ok()?;
    let token = token.trim();

    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

async fn logout_tiktok() -> Result<(), String> {
    let Some(token) = load_session_token() else {
        return Err("No saved TikTok session.".into());
    };

    let response = reqwest::Client::new()
        .post("https://tiktokbridge-auth.khits-sts.workers.dev/logout")
        .json(&json!({ "session_token": token }))
        .send()
        .await
        .map_err(|e| format!("Could not contact the login server: {e}"))?;

    if !response.status().is_success() {
        return Err(format!("Login server returned HTTP {}.", response.status()));
    }

    let result = response.json::<Value>().await
        .map_err(|_| "Invalid response from the login server.".to_string())?;

    if result.get("success").and_then(Value::as_bool) != Some(true) {
        return Err("The login server did not confirm logout.".into());
    }

    delete_session_token()
}

fn delete_session_token() -> Result<(), String> {
    let output = Command::new("secret-tool")
        .args(["clear", "application", "tiktokbridge"])
        .output()
        .map_err(|e| format!("Could not access Linux keyring: {e}"))?;

    if !output.status.success() {
        return Err("Could not remove the saved session.".into());
    }

    let username_output = Command::new("secret-tool")
        .args(["clear", "application", "tiktokbridge_username"])
        .output()
        .map_err(|e| format!("Could not clear saved username: {e}"))?;

    if !username_output.status.success() {
        return Err("Session removed, but saved username could not be cleared.".into());
    }

    Ok(())
}
