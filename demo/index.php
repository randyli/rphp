<?php
$page_title = "Home";
require "includes/auth.php";

$page = intval($_GET["page"] ?? "1");
$page = match (true) {
    $page < 1 => 1,
    default => $page,
};
$per_page = 10;
$offset = ($page - 1) * $per_page;

$posts = db_query("SELECT p.id, p.title, p.created_at, u.username FROM posts p JOIN users u ON p.user_id = u.id ORDER BY p.id DESC LIMIT 10 OFFSET ?", [$offset]);
$total_rows = db_query("SELECT COUNT(*) as cnt FROM posts", []);
$total = 0;
if (count($total_rows) > 0) {
    $total = intval($total_rows[0]["cnt"]);
}

require "includes/header.php";
?>

    <header class="hero">
        <h1>RPHP BBS</h1>
        <p>A simple forum powered by RPHP - PHP interpreter written in Rust</p>
    </header>

    <main>
        <section class="card full-width">
            <div class="section-header">
                <h2>Posts (<?php echo $total; ?>)</h2>
<?php if ($is_logged_in > 0) { ?>
                <a href="/post.php" class="btn">New Post</a>
<?php } ?>
            </div>
<?php if ($total < 1) { ?>
            <div class="empty-state">No posts yet. Be the first to post!</div>
<?php } ?>
<?php if (count($posts) > 0) { ?>
            <div class="post-list">
<?php foreach ($posts as $post) { ?>
                <div class="post-item">
                    <a href="/topic.php?id=<?php echo $post["id"]; ?>" class="post-title"><?php echo htmlspecialchars($post["title"]); ?></a>
                    <div class="post-meta">by <strong><?php echo htmlspecialchars($post["username"]); ?></strong> | <?php echo $post["created_at"]; ?></div>
                </div>
<?php } ?>
            </div>
<?php } ?>
<?php
$has_prev = $page > 1;
$has_next = ($offset + $per_page) < $total;
if ($has_prev || $has_next) { ?>
            <div class="pagination">
<?php if ($has_prev) { ?>
                <a href="/?page=<?php echo $page - 1; ?>" class="btn btn-sm">Previous</a>
<?php } ?>
                <span class="page-info">Page <?php echo $page; ?></span>
<?php if ($has_next) { ?>
                <a href="/?page=<?php echo $page + 1; ?>" class="btn btn-sm">Next</a>
<?php } ?>
            </div>
<?php } ?>
        </section>
    </main>

<?php require "includes/footer.php"; ?>
