<?php
// Test type casting

// (int) cast
$a = (int)"42";
echo $a; // 42

$b = (int)3.14;
echo $b; // 3

// (float) cast
$c = (float)"3.5";
echo $c; // 3.5

// (string) cast
$d = (string)123;
echo $d; // 123

// (bool) cast
$e = (bool)1;
if ($e) {
    echo "true";
}

$f = (bool)0;
if (!$f) {
    echo "false";
}
