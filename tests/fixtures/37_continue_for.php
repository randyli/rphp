<?php
// Test continue in for loop
for ($i = 0; $i < 5; $i = $i + 1) {
    if ($i == 2) {
        continue;
    }
    echo $i;
}
