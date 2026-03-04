<?php
// Test compound assignment on object properties

class Counter {
    public $count = 0;
    public $name = "counter";
}

$c = new Counter();
$c->count += 5;
echo $c->count;   // 5

$c->count -= 2;
echo $c->count;   // 3

$c->count *= 4;
echo $c->count;   // 12

$c->name .= "_v2";
echo $c->name;    // counter_v2
