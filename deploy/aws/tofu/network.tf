resource "aws_vpc" "cell" {
  cidr_block           = var.vpc_cidr
  enable_dns_support   = true
  enable_dns_hostnames = true

  tags = {
    Name = local.name
  }
}

resource "aws_internet_gateway" "cell" {
  vpc_id = aws_vpc.cell.id
}

resource "aws_subnet" "public" {
  count                   = var.zone_count
  vpc_id                  = aws_vpc.cell.id
  availability_zone       = local.zones[count.index]
  cidr_block              = cidrsubnet(var.vpc_cidr, 8, count.index)
  map_public_ip_on_launch = false

  tags = {
    Name = "${local.name}-public-${local.zones[count.index]}"
  }
}

resource "aws_subnet" "private" {
  count                   = var.zone_count
  vpc_id                  = aws_vpc.cell.id
  availability_zone       = local.zones[count.index]
  cidr_block              = cidrsubnet(var.vpc_cidr, 8, 100 + count.index)
  map_public_ip_on_launch = false

  tags = {
    Name = "${local.name}-private-${local.zones[count.index]}"
  }
}

resource "aws_route_table" "public" {
  vpc_id = aws_vpc.cell.id

  route {
    cidr_block = "0.0.0.0/0"
    gateway_id = aws_internet_gateway.cell.id
  }
}

resource "aws_route_table_association" "public" {
  count          = var.zone_count
  subnet_id      = aws_subnet.public[count.index].id
  route_table_id = aws_route_table.public.id
}

resource "aws_security_group" "nat" {
  name        = "${local.name}-nat"
  description = "The NAT instance forwards what the private subnets send out."
  vpc_id      = aws_vpc.cell.id

  ingress {
    description = "From the private subnets"
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = aws_subnet.private[*].cidr_block
  }

  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }
}

resource "aws_instance" "nat" {
  ami                         = data.aws_ami.debian_arm64.id
  instance_type               = var.nat_instance_type
  subnet_id                   = aws_subnet.public[0].id
  vpc_security_group_ids      = [aws_security_group.nat.id]
  source_dest_check           = false
  associate_public_ip_address = true
  user_data_replace_on_change = true

  user_data = <<-SCRIPT
    #!/bin/sh
    set -eu
    echo 'net.ipv4.ip_forward = 1' > /etc/sysctl.d/90-nessa-nat.conf
    sysctl --system
    export DEBIAN_FRONTEND=noninteractive
    until apt-get update && apt-get install -y --no-install-recommends nftables; do
      sleep 5
    done
    cat > /etc/nftables.conf <<'RULES'
    flush ruleset
    table ip nessa_nat {
      chain postrouting {
        type nat hook postrouting priority srcnat;
        ip saddr ${var.vpc_cidr} ip daddr != ${var.vpc_cidr} masquerade
      }
    }
    RULES
    systemctl enable --now nftables.service
    systemctl restart nftables.service
  SCRIPT

  metadata_options {
    http_endpoint               = "enabled"
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
  }

  root_block_device {
    volume_type = "gp3"
    volume_size = 8
    encrypted   = true
  }

  tags = {
    Name = "${local.name}-nat"
  }

  lifecycle {
    ignore_changes = [ami]
  }
}

resource "aws_eip" "nat" {
  domain   = "vpc"
  instance = aws_instance.nat.id
}

resource "aws_route_table" "private" {
  vpc_id = aws_vpc.cell.id

  route {
    cidr_block           = "0.0.0.0/0"
    network_interface_id = aws_instance.nat.primary_network_interface_id
  }
}

resource "aws_route_table_association" "private" {
  count          = var.zone_count
  subnet_id      = aws_subnet.private[count.index].id
  route_table_id = aws_route_table.private.id
}

resource "aws_vpc_endpoint" "s3" {
  vpc_id            = aws_vpc.cell.id
  service_name      = "com.amazonaws.${var.region}.s3"
  vpc_endpoint_type = "Gateway"
  route_table_ids   = [aws_route_table.public.id, aws_route_table.private.id]
}
