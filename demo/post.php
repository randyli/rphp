<?php
$page_title = "New Post";
require "includes/auth.php";

if ($is_logged_in < 1) {
    header("Location: /login.php");
    http_response_code(302);
}

$error = "";

$method = $_SERVER["REQUEST_METHOD"] ?? "GET";
if ($method === "POST") {
    $title = trim($_POST["title"] ?? "");
    $content = trim($_POST["content"] ?? "");

    if (strlen($title) < 1) {
        $error = "Title is required.";
    }
    if (strlen($content) < 1) {
        $error = "Content is required.";
    }

    if (strlen($error) < 1) {
        db_execute("INSERT INTO posts (user_id, title, content) VALUES (?, ?, ?)", [$current_user_id, $title, $content]);
        $post_id = db_last_insert_id();
        header("Location: /topic.php?id=" . $post_id);
        http_response_code(302);
    }
}

require "includes/header.php";
?>

    <main>
        <section class="card full-width">
            <h2>Create New Post</h2>
<?php if (strlen($error) > 0) { ?>
            <div class="error"><?php echo htmlspecialchars($error); ?></div>
<?php } ?>
            <form method="POST" action="/post.php">
                <div class="form-group">
                    <label>Title</label>
                    <input type="text" name="title" placeholder="Post title" required>
                </div>
                <div class="form-group">
                    <label>Content</label>
                    <textarea name="content" rows="10" placeholder="Write your post content here..." required></textarea>
                </div>
                <button type="submit" class="btn">Publish</button>
                <a href="/" class="btn btn-secondary">Cancel</a>
            </form>
        </section>
    </main>

<?php require "includes/footer.php"; ?>
