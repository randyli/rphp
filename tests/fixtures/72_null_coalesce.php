<?php
// Test null coalescing operator ??

$a = null;
$b = $a ?? "default";
echo $b;       // default

$c = "hello";
$d = $c ?? "default";
echo $d;       // hello

$e = null;
$f = null;
$g = $e ?? $f ?? "fallback";
echo $g;       // fallback
