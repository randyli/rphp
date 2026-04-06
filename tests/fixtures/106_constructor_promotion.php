<?php

// Test constructor property promotion
class User {
    public function __construct(
        public string $name,
        private int $age
    ) {}

    public function getAge() {
        return $this->age;
    }
}

$user = new User('Alice', 30);
echo $user->name;
echo $user->getAge();

// Test with default values
class Config {
    public function __construct(
        public string $host = 'localhost',
        public int $port = 8080
    ) {}
}

$cfg = new Config();
echo $cfg->host;
echo $cfg->port;

$cfg2 = new Config('example.com', 443);
echo $cfg2->host;
echo $cfg2->port;

// Test mixed: regular params + promoted
class Mixed {
    public function __construct(
        public string $x,
        $regular,
        private int $y
    ) {
        echo $regular;
    }
}

$m = new Mixed('A', '-', 99);
echo $m->x;
echo $m->y;
