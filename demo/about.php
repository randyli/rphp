<?php
$page_title = "About RPHP";

enum MilestonePhase: int {
    case Lexer = 1;
    case Compiler = 2;
    case Functions = 3;
    case Closures = 4;
    case Traits = 5;
    case Server = 6;
}

class Milestone {
    public $phase;
    public $label;

    public function __construct(MilestonePhase $phase, string $label) {
        $this->phase = $phase;
        $this->label = $label;
    }

    public function display(): string {
        return "Phase " . $this->phase->value . ": " . $this->label;
    }
}

$milestones = [
    new Milestone(MilestonePhase::Lexer, "Lexer & Parser"),
    new Milestone(MilestonePhase::Compiler, "Compiler & VM"),
    new Milestone(MilestonePhase::Functions, "Functions & Classes"),
    new Milestone(MilestonePhase::Closures, "Closures & Exceptions"),
    new Milestone(MilestonePhase::Traits, "Traits & Namespaces"),
    new Milestone(MilestonePhase::Server, "HTTP Server"),
];

$stats_labels = ["Language", "Test Cases", "LOC", "Built-in Functions"];
$stats_values = ["Rust", "108", "~10000", "25+"];
$stats_count = count($stats_labels);
?>
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title><?php echo $page_title; ?></title>
    <link rel="stylesheet" href="/style.css">
</head>
<body>
    <nav>
        <div class="nav-inner">
            <a href="/" class="logo">RPHP</a>
            <div class="nav-links">
                <a href="/">Home</a>
                <a href="/about.php">About</a>
                <a href="/greet.php">Greet</a>
            </div>
        </div>
    </nav>

    <header class="hero">
        <h1><?php echo $page_title; ?></h1>
        <p>A PHP interpreter built from scratch in Rust.</p>
    </header>

    <main>
        <section class="card full-width">
            <h2>Project Stats</h2>
            <table>
<?php for ($i = 0; $i < $stats_count; $i++) { ?>
                <tr><td><?php echo $stats_labels[$i]; ?></td><td><?php echo $stats_values[$i]; ?></td></tr>
<?php } ?>
            </table>
        </section>

        <section class="card full-width">
            <h2>Development Milestones</h2>
            <ul>
<?php foreach ($milestones as $m) { ?>
                <li><?php echo $m->display(); ?></li>
<?php } ?>
            </ul>
        </section>

        <section class="card full-width">
            <h2>Architecture</h2>
            <p>PHP Source -> Lexer -> Tokens -> Parser -> AST -> Compiler -> Opcodes -> VM</p>
            <p>The web server uses axum for HTTP handling with tokio async runtime. Each request spawns a fresh VM instance via spawn_blocking, ensuring isolation between requests.</p>
        </section>

        <section class="card">
            <h2>Supported Syntax</h2>
            <ul>
                <li>Variables & Operators</li>
                <li>If / Else / Switch</li>
                <li>While / For / Foreach</li>
                <li>Functions & Closures</li>
                <li>Classes & Inheritance</li>
                <li>Traits & Interfaces</li>
                <li>Exceptions</li>
                <li>Namespaces</li>
                <li>PHP 8: Match, Enums, Readonly, Named Args</li>
            </ul>
        </section>

        <section class="card">
            <h2>Client Clock</h2>
            <p>Server-rendered at request time.</p>
            <p>JS-updated: <strong id="client-clock">loading...</strong></p>
        </section>
    </main>

    <footer>
        <p>Powered by RPHP | PHP in Rust</p>
    </footer>

    <script src="/app.js"></script>
</body>
</html>
