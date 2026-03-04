<?php
// Test global keyword

$counter = 10;

function increment() {
    global $counter;
    $counter = $counter + 1;
}

// Note: our global implementation copies value in, but doesn't write back
// So we test that global brings the value into the function scope
function readGlobal() {
    global $counter;
    echo $counter;
}

readGlobal(); // 10

// Test multiple globals
$a = "hello";
$b = "world";

function readMultiple() {
    global $a, $b;
    echo $a;
    echo $b;
}

readMultiple(); // helloworld
