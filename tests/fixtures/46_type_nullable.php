<?php
// Test nullable types

function maybeInt(?int $x): ?int {
    return $x;
}

function maybeString(?string $s): ?string {
    return $s;
}

echo maybeInt(42);
echo maybeString("test");
