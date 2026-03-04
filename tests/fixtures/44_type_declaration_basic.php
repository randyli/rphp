<?php
function add(int $a, int $b): int {
    return $a + $b;
}

function greet(string $name): string {
    return "Hello" . $name;
}

function isValid(bool $check): bool {
    return $check;
}

echo add(5, 10);
echo greet("World");
echo isValid(true);
