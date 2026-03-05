<?php
$page_title = "Login";
require "includes/auth.php";

$error = "";

if ($is_logged_in > 0) {
    header("Location: /");
    http_response_code(302);
}

$method = $_SERVER["REQUEST_METHOD"] ?? "GET";
if ($method === "POST") {
    $username = trim($_POST["username"] ?? "");
    $password = $_POST["password"] ?? "";

    if (strlen($username) < 1) {
        $error = "Please enter your username.";
    }
    if (strlen($password) < 1) {
        $error = "Please enter your password.";
    }

    if (strlen($error) < 1) {
        $pw_hash = hash_password($password);
        $users = db_query("SELECT id, username FROM users WHERE username = ? AND password_hash = ?", [$username, $pw_hash]);
        if (count($users) < 1) {
            $error = "Invalid username or password.";
        }
    }

    if (strlen($error) < 1) {
        $user_id = intval($users[0]["id"]);
        $now = time();
        $token = make_token($username, $now);
        $expires = $now + 604800;
        db_execute("INSERT INTO sessions (user_id, token, expires_at) VALUES (?, ?, ?)", [$user_id, $token, $expires]);
        $cookie_header = "Set-Cookie: bbs_token=" . $token . "; Path=/; HttpOnly";
        header($cookie_header);
        header("Location: /");
        http_response_code(302);
    }
}

require "includes/header.php";
?>

    <main>
        <section class="card full-width auth-card">
            <h2>Login</h2>
<?php if (strlen($error) > 0) { ?>
            <div class="error"><?php echo htmlspecialchars($error); ?></div>
<?php } ?>
            <form method="POST" action="/login.php">
                <div class="form-group">
                    <label>Username</label>
                    <input type="text" name="username" placeholder="Your username" required>
                </div>
                <div class="form-group">
                    <label>Password</label>
                    <input type="password" name="password" placeholder="Your password" required>
                </div>
                <button type="submit" class="btn">Login</button>
            </form>
            <p class="auth-link">Don't have an account? <a href="/register.php">Register here</a></p>
        </section>
    </main>

<?php require "includes/footer.php"; ?>
