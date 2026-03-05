<?php
// Test combining all Batch 1 features

// Compound assignment with increment
$x = 10;
$x += $x++;   // $x += 10, then x becomes 21 (10 + 10 = 20, but x was already 11 from post-inc... let me simplify)

// Simpler combined test
$total = 0;
for ($i = 0; $i < 5; $i++) {
    $total += $i;
}
echo $total;  // 10

// Spaceship in sorting context
$a = 3;
$b = 7;
$cmp = $a <=> $b;
echo $cmp;    // -1

// Null coalescing with array append
$items = [];
$val = null;
$items[] = $val ?? "default_item";
echo $items[0]; // default_item

// Compound string concat
$msg = "Result";
$msg .= ": ";
$msg .= "OK";
echo $msg;    // Result: OK
