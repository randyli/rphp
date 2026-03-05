<?php
$page_title = "View Post";
require "includes/auth.php";

$post_id = intval($_GET["id"] ?? "0");

$posts = db_query("SELECT p.id, p.title, p.content, p.created_at, p.user_id, u.username FROM posts p JOIN users u ON p.user_id = u.id WHERE p.id = ?", [$post_id]);

if (count($posts) < 1) {
    header("Location: /");
    http_response_code(302);
}

$post = $posts[0];
$page_title = $post["title"];

require "includes/header.php";
?>

    <main>
        <section class="card full-width">
            <div class="topic-header">
                <h2><?php echo htmlspecialchars($post["title"]); ?></h2>
                <div class="post-meta">
                    by <strong><?php echo htmlspecialchars($post["username"]); ?></strong> | <?php echo $post["created_at"]; ?>
                </div>
            </div>
            <div class="topic-content">
                <?php $safe_content = htmlspecialchars($post["content"]); $display_content = str_replace("\n", "<br>", $safe_content); echo $display_content; ?>
            </div>
            <div class="topic-actions">
                <a href="/" class="btn btn-secondary">Back to Posts</a>
            </div>
        </section>
    </main>

<?php require "includes/footer.php"; ?>
