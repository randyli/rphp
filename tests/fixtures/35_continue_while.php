<?php
// Test continue in while loop
$i = 0;
while ($i < 5) {
    $i = $i + 1;
    if ($i == 3) {
        continue;
    }
    echo $i;
}
